/**
 * Better Auth's /update-user and /sign-up/email write any declared user field whose `input`
 * is not false straight to the row. `handle` used to be writable that way, which let anyone
 * take a reserved staff handle (`admin`, `support`, ...) or a name released a moment ago,
 * skipping every rule `changeHandle` enforces. Every custom user field is server-written only.
 */
import { describe, expect, it, vi } from 'vitest';
import { parseUserInput } from 'better-auth/db';
import type { BetterAuthOptions } from 'better-auth';

const h = vi.hoisted(() => ({ options: null as null | BetterAuthOptions }));

vi.mock('better-auth', async (orig) => ({
  ...(await orig<object>()),
  betterAuth: (o: BetterAuthOptions) => {
    h.options = o;
    return { api: {} };
  },
}));
vi.mock('@/lib/prisma.server', () => ({ prisma: new Proxy({}, { get: () => new Proxy({}, { get: () => vi.fn() }) }) }));

const SERVER_ONLY = ['username', 'handle', 'isAdmin', 'isVerified', 'bannedUntil'] as const;

async function options(): Promise<BetterAuthOptions> {
  if (!h.options) await import('@/lib/auth');
  return h.options!;
}

describe('custom user fields', () => {
  it('declares every custom field input: false', async () => {
    const fields = (await options()).user?.additionalFields ?? {};
    for (const key of SERVER_ONLY) {
      expect(fields[key], key).toBeDefined();
      expect(fields[key]!.input, key).toBe(false);
    }
  });

  it('refuses a handle sent to /update-user', async () => {
    const opts = await options();
    expect(() => parseUserInput(opts, { handle: 'admin' }, 'update')).toThrow(/handle is not allowed/);
    expect(() => parseUserInput(opts, { bannedUntil: null, isAdmin: true }, 'update')).toThrow(/not allowed/);
  });

  it('refuses a handle or username sent to /sign-up/email', async () => {
    const opts = await options();
    expect(() => parseUserInput(opts, { handle: 'support' }, 'create')).toThrow(/handle is not allowed/);
    expect(() => parseUserInput(opts, { username: 'moderator' }, 'create')).toThrow(/username is not allowed/);
  });

  it('still accepts the fields a client may send', async () => {
    const opts = await options();
    expect(() => parseUserInput(opts, {}, 'update')).not.toThrow();
  });
});
