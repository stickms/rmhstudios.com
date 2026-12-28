/**
 * A passkey is a way in that skips the password and the second factor and outlives a password reset, so adding one
 * follows the same rules as connecting a provider:
 *
 *  - both halves of registration need a session created in the last ten minutes (the consolidation plugin's
 *    recent-sign-in rule, `NEEDS_RECENT_SIGN_IN`), not Better Auth's 24-hour fresh age;
 *  - adding or removing one is announced to the account in-app and by email (`NOTIFIED_EVENTS`).
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  getSessionFromCtx: vi.fn(),
  notifySignInChange: vi.fn(async () => {}),
  recordSecurityEvent: vi.fn(async () => {}),
}));

vi.mock('better-auth/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('better-auth/api')>()),
  getSessionFromCtx: h.getSessionFromCtx,
}));
vi.mock('@/lib/db.server', () => ({ db: {} }));
vi.mock('@/lib/admin-audit.server', () => ({ logAdminAction: vi.fn() }));
vi.mock('@/lib/auth/account-history.server', () => ({ findAccountHistory: vi.fn() }));
vi.mock('@/lib/auth/security-notice.server', () => ({ notifySignInChange: h.notifySignInChange }));
vi.mock('@/lib/auth/security-log.server', () => ({ recordSecurityEvent: h.recordSecurityEvent }));

import { NEEDS_RECENT_SIGN_IN, consolidation } from '@/lib/auth/consolidation.server';
import { NOTIFIED_EVENTS, captureSecurityActor, recordSecurityAfter } from '@/lib/auth/security-hooks.server';
import { FRESH_SESSION_MS, SESSION_NOT_FRESH } from '@/lib/auth/providers';

const REGISTRATION = ['/passkey/generate-register-options', '/passkey/verify-registration'];

beforeEach(() => vi.clearAllMocks());

describe('passkey registration needs a recent sign-in', () => {
  const hook = consolidation().hooks.before[0]!;
  const run = (path: string) =>
    (hook.handler as (ctx: unknown) => Promise<unknown>)({ path, context: {}, headers: new Headers() });

  it('both registration endpoints are under the rule', () => {
    for (const path of REGISTRATION) {
      expect(NEEDS_RECENT_SIGN_IN.has(path)).toBe(true);
      expect(hook.matcher({ path } as never)).toBe(true);
    }
    // Signing in with a passkey is not.
    expect(hook.matcher({ path: '/passkey/verify-authentication' } as never)).toBe(false);
  });

  it('refuses a session older than ten minutes', async () => {
    h.getSessionFromCtx.mockResolvedValue({
      session: { createdAt: new Date(Date.now() - FRESH_SESSION_MS - 60_000) },
      user: { id: 'u1' },
    });
    for (const path of REGISTRATION) {
      await expect(run(path)).rejects.toMatchObject({ statusCode: 403, body: { code: SESSION_NOT_FRESH } });
    }
    // The session row is read, never the cookie cache.
    expect(h.getSessionFromCtx).toHaveBeenCalledWith(expect.anything(), { disableCookieCache: true });
  });

  it('lets a fresh session through', async () => {
    h.getSessionFromCtx.mockResolvedValue({ session: { createdAt: new Date() }, user: { id: 'u1' } });
    for (const path of REGISTRATION) await expect(run(path)).resolves.toBeUndefined();
  });
});

describe('adding or removing a passkey is announced', () => {
  it('maps both events to a notice', () => {
    expect(NOTIFIED_EVENTS.passkey_added).toBe('passkey_added');
    expect(NOTIFIED_EVENTS.passkey_removed).toBe('passkey_removed');
  });

  /** The request both halves of a hook share (the actor is keyed by it). */
  let request: Request;

  function ctx(path: string, returned?: unknown) {
    return {
      path,
      request,
      body: {},
      getSignedCookie: vi.fn(async () => 'token'),
      context: {
        secret: 's',
        authCookies: { sessionToken: { name: 'session_token' } },
        internalAdapter: { findSession: vi.fn(async () => ({ user: { id: 'u1' }, session: { id: 's1' } })) },
        returned,
      },
    } as never;
  }

  it('a registered passkey notifies the account', async () => {
    request = new Request('https://rmhstudios.com/api/auth/passkey/verify-registration', { method: 'POST' });
    await captureSecurityActor(ctx('/passkey/verify-registration'));
    await recordSecurityAfter(ctx('/passkey/verify-registration', { id: 'pk1' }));
    expect(h.recordSecurityEvent).toHaveBeenCalledWith(
      expect.objectContaining({ userId: 'u1', kind: 'passkey_added' }),
    );
    expect(h.notifySignInChange).toHaveBeenCalledWith('u1', { kind: 'passkey_added' });
  });

  it('a failed registration notifies nobody', async () => {
    request = new Request('https://rmhstudios.com/api/auth/passkey/verify-registration', { method: 'POST' });
    await captureSecurityActor(ctx('/passkey/verify-registration'));
    await recordSecurityAfter(ctx('/passkey/verify-registration', new Error('bad attestation')));
    expect(h.notifySignInChange).not.toHaveBeenCalled();
  });

  it('a removed passkey notifies the account', async () => {
    request = new Request('https://rmhstudios.com/api/auth/passkey/delete-passkey', { method: 'POST' });
    await captureSecurityActor(ctx('/passkey/delete-passkey'));
    await recordSecurityAfter(ctx('/passkey/delete-passkey', { status: true }));
    expect(h.notifySignInChange).toHaveBeenCalledWith('u1', { kind: 'passkey_removed' });
  });
});
