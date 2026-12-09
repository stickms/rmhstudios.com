/**
 * The email code only confirms the unconfirmed address of a password account (`lib/auth/verification-code.server.ts`),
 * run through a real Better Auth instance on the memory adapter with the emailOTP plugin set up as `lib/auth.ts` sets it:
 *
 *  - `/email-otp/verify-email` with a valid code for a confirmed, two-factor or passwordless account is refused like a
 *    wrong code, and no session is created (it used to sign in past the password and the second factor);
 *  - a password account not yet confirmed is still confirmed and signed in by its code;
 *  - `/email-otp/send-verification-otp` mails nothing to the accounts it refuses, and at most
 *    `VERIFY_CODES_PER_HOUR` codes an hour to any one account, whatever the number of IPs asking.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { betterAuth } from 'better-auth';
import { memoryAdapter } from 'better-auth/adapters/memory';
import { createAuthMiddleware } from 'better-auth/api';
import { emailOTP } from 'better-auth/plugins';

type Row = Record<string, unknown>;
const db: Record<string, Row[]> = { user: [], session: [], account: [], verification: [] };

const h = vi.hoisted(() => ({
  sendEmail: vi.fn(async (_input: unknown) => true),
  redisRateLimit: vi.fn(async (..._a: unknown[]): Promise<{ allowed: boolean } | null> => null),
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    user: {
      findUnique: vi.fn(async ({ where }: { where: { email: string } }) => {
        const row = db.user!.find((u) => u.email === where.email);
        return row
          ? { id: row.id, emailVerified: row.emailVerified ?? false, twoFactorEnabled: row.twoFactorEnabled ?? false }
          : null;
      }),
    },
    account: {
      findFirst: vi.fn(async ({ where }: { where: { userId: string; providerId: string } }) => {
        const row = db.account!.find((a) => a.userId === where.userId && a.providerId === where.providerId);
        return row ? { id: row.id } : null;
      }),
    },
  },
}));
vi.mock('@/lib/email/send.server', () => ({ sendEmail: h.sendEmail }));
vi.mock('@/lib/redis.server', () => ({ redisRateLimit: h.redisRateLimit }));

import {
  VERIFY_CODES_PER_HOUR,
  assertCodeMayConfirm,
  onVerificationCodeRequested,
  refuseCodeForAccount,
} from '@/lib/auth/verification-code.server';

const ORIGIN = 'https://rmhstudios.com';
const message = (otp: string) => ({ subject: `${otp} is your code`, html: otp, text: otp });

const auth = betterAuth({
  baseURL: ORIGIN,
  secret: 'test-secret-test-secret-test-secret-0123456789',
  database: memoryAdapter(db),
  emailAndPassword: { enabled: true },
  emailVerification: {
    autoSignInAfterVerification: true,
    beforeEmailVerification: async (user) => assertCodeMayConfirm(user),
  },
  user: {
    additionalFields: {
      twoFactorEnabled: { type: 'boolean', required: false, defaultValue: false, input: false },
    },
  },
  hooks: {
    before: createAuthMiddleware(async (ctx) => {
      await refuseCodeForAccount(ctx);
    }),
  },
  plugins: [
    emailOTP({
      otpLength: 6,
      expiresIn: 600,
      allowedAttempts: 5,
      storeOTP: 'hashed',
      disableSignUp: true,
      sendVerificationOTP: async (data) => {
        onVerificationCodeRequested(data, message);
      },
    }),
  ],
});

function post(path: string, body: unknown, ip = '203.0.113.1'): Promise<Response> {
  return auth.handler(
    new Request(`${ORIGIN}/api/auth${path}`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', origin: ORIGIN, 'x-forwarded-for': ip },
      body: JSON.stringify(body),
    }),
  );
}

let n = 0;
/** An account; with a password (a `credential` account row) unless `providerId` names a provider instead. */
function seedUser(over: Row = {}, providerId = 'credential'): { id: string; email: string } {
  const id = `user-${++n}`;
  const email = `member${n}@example.com`;
  const now = new Date();
  db.user!.push({
    id,
    email,
    name: 'Member',
    emailVerified: false,
    twoFactorEnabled: false,
    createdAt: now,
    updatedAt: now,
    ...over,
  });
  db.account!.push({ id: `acct-${n}`, userId: id, providerId, accountId: id, createdAt: now, updatedAt: now });
  return { id, email };
}

async function code(email: string): Promise<string> {
  return auth.api.createVerificationOTP({ body: { email, type: 'email-verification' } });
}

/** Let the fire-and-forget send finish. */
const settle = () => new Promise((r) => setTimeout(r, 0));

const sessionsOf = (userId: string) => db.session!.filter((s) => s.userId === userId);

beforeEach(() => {
  h.sendEmail.mockClear();
  h.redisRateLimit.mockClear();
});

describe('/email-otp/verify-email', () => {
  it('refuses a valid code for a confirmed account, like a wrong code, and creates no session', async () => {
    const { id, email } = seedUser({ emailVerified: true });
    const res = await post('/email-otp/verify-email', { email, otp: await code(email) });
    expect(res.status).toBe(400);
    expect(((await res.json()) as { code?: string }).code).toBe('INVALID_OTP');
    expect(res.headers.getSetCookie()).toEqual([]);
    expect(sessionsOf(id)).toEqual([]);
  });

  it('refuses a valid code for a two-factor account, confirmed or not', async () => {
    for (const emailVerified of [true, false]) {
      const { id, email } = seedUser({ emailVerified, twoFactorEnabled: true });
      const res = await post('/email-otp/verify-email', { email, otp: await code(email) });
      expect(res.status).toBe(400);
      expect(res.headers.getSetCookie()).toEqual([]);
      expect(sessionsOf(id)).toEqual([]);
      expect(db.user!.find((u) => u.id === id)!.emailVerified).toBe(emailVerified);
    }
  });

  it('refuses a valid code for an account with no password whose address a provider passed on unconfirmed', async () => {
    const { id, email } = seedUser({}, 'github');
    const res = await post('/email-otp/verify-email', { email, otp: await code(email) });
    expect(res.status).toBe(400);
    expect(res.headers.getSetCookie()).toEqual([]);
    expect(sessionsOf(id)).toEqual([]);
    expect(db.user!.find((u) => u.id === id)!.emailVerified).toBe(false);
  });

  it('still confirms the address of a new password account and signs it in', async () => {
    const { id, email } = seedUser();
    const res = await post('/email-otp/verify-email', { email, otp: await code(email) });
    expect(res.status).toBe(200);
    expect(res.headers.getSetCookie().some((c) => c.includes('session_token'))).toBe(true);
    expect(sessionsOf(id)).toHaveLength(1);
    expect(db.user!.find((u) => u.id === id)!.emailVerified).toBe(true);
  });

  it('still answers a wrong code for an unconfirmed account as a wrong code', async () => {
    const { id, email } = seedUser();
    await code(email);
    const res = await post('/email-otp/verify-email', { email, otp: '000000' });
    expect(res.status).toBe(400);
    expect(sessionsOf(id)).toEqual([]);
  });
});

describe('/email-otp/send-verification-otp', () => {
  it('mails no code to a confirmed, two-factor or passwordless account', async () => {
    const accounts = [seedUser({ emailVerified: true }), seedUser({ twoFactorEnabled: true }), seedUser({}, 'discord')];
    for (const { email } of accounts) {
      const res = await post('/email-otp/send-verification-otp', { email, type: 'email-verification' });
      expect(res.status).toBe(200);
      await settle();
    }
    expect(h.sendEmail).not.toHaveBeenCalled();
  });

  it('mails an unconfirmed password account its code', async () => {
    const { email } = seedUser();
    const res = await post('/email-otp/send-verification-otp', { email, type: 'email-verification' });
    expect(res.status).toBe(200);
    await settle();
    expect(h.sendEmail).toHaveBeenCalledTimes(1);
    expect(h.sendEmail.mock.calls[0]![0]).toMatchObject({ to: email });
  });

  it('caps the codes one account receives an hour, whatever the number of IPs asking', async () => {
    const { email } = seedUser();
    for (let i = 0; i < VERIFY_CODES_PER_HOUR + 3; i++) {
      const res = await post(
        '/email-otp/send-verification-otp',
        { email, type: 'email-verification' },
        `198.51.100.${i + 1}`,
      );
      expect(res.status).toBe(200);
      await settle();
    }
    expect(h.sendEmail).toHaveBeenCalledTimes(VERIFY_CODES_PER_HOUR);
  });

  it('uses the shared counter when Redis answers', async () => {
    const { email } = seedUser();
    h.redisRateLimit.mockResolvedValueOnce({ allowed: false });
    onVerificationCodeRequested({ email, otp: '123456', type: 'email-verification' }, message);
    await settle();
    expect(h.redisRateLimit).toHaveBeenCalledWith(
      expect.stringMatching(/^verify-code:/),
      VERIFY_CODES_PER_HOUR,
      3_600_000,
    );
    expect(h.sendEmail).not.toHaveBeenCalled();
  });

  it('sends nothing for any other kind of code', async () => {
    const { email } = seedUser();
    onVerificationCodeRequested({ email, otp: '123456', type: 'sign-in' }, message);
    await settle();
    expect(h.sendEmail).not.toHaveBeenCalled();
  });
});
