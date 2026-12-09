/**
 * What Better Auth's own endpoints may write to the user row (`lib/auth/user-writes.server.ts`), run through a real Better
 * Auth instance on the memory adapter with the site's field config and hooks:
 *
 *  - `handle` and `username` cannot be set through `/update-user` or `/sign-up/email` (a handle changes only through
 *    `changeHandle`, which owns the reserved names, the cooldown and the reclaim block);
 *  - `/update-user` takes only a name within the profile form's limit and no foreign or `data:` image;
 *  - a provider sign-in refreshes the name and avatar but never moves the account to the provider's email (or to
 *    Steam's placeholder address), while a provider confirming the same address still marks it verified.
 */
import { describe, expect, it } from 'vitest';
import { z } from 'zod';
import { betterAuth } from 'better-auth';
import { memoryAdapter } from 'better-auth/adapters/memory';
import { createAuthEndpoint, createAuthMiddleware } from 'better-auth/api';
import { handleOAuthUserInfo } from 'better-auth/oauth2';
import { placeholderEmail } from '@/lib/auth/providers';
import {
  AUTH_NAME_MAX,
  USER_ADDITIONAL_FIELDS,
  assertAuthUserInput,
  isProviderSignIn,
  keepEmailOnSignIn,
} from '@/lib/auth/user-writes.server';

const ORIGIN = 'https://rmhstudios.com';

type Row = Record<string, unknown>;
const db: Record<string, Row[]> = { user: [], session: [], account: [], verification: [] };

const providerSignInBody = z.object({
  accountId: z.string(),
  email: z.string(),
  emailVerified: z.boolean(),
  name: z.string(),
});

const auth = betterAuth({
  baseURL: ORIGIN,
  secret: 'test-secret-test-secret-test-secret-0123456789',
  database: memoryAdapter(db),
  emailAndPassword: { enabled: true },
  user: { additionalFields: USER_ADDITIONAL_FIELDS },
  hooks: {
    before: createAuthMiddleware(async (ctx) => {
      assertAuthUserInput(ctx.path, ctx.body);
    }),
  },
  databaseHooks: {
    user: {
      update: {
        before: async (data, ctx) => keepEmailOnSignIn(data, ctx?.path),
      },
    },
  },
  plugins: [
    {
      id: 'test-provider',
      endpoints: {
        // Stands in for the Steam plugin's callback: the same Better Auth call, on the same path.
        testProviderSignIn: createAuthEndpoint(
          '/steam/callback',
          { method: 'POST', body: providerSignInBody },
          async (ctx) => {
            const result = await handleOAuthUserInfo(ctx, {
              userInfo: {
                id: ctx.body.accountId,
                email: ctx.body.email,
                emailVerified: ctx.body.emailVerified,
                name: ctx.body.name,
                image: null,
              },
              account: { providerId: 'steam', accountId: ctx.body.accountId },
              callbackURL: '/',
              overrideUserInfo: true,
              source: { method: 'oauth', oauth: { providerId: 'steam' } },
            });
            return ctx.json({ error: result.error ?? null });
          },
        ),
        // Any other path that writes the email (as the change-email flow does) is left alone.
        testSetEmail: createAuthEndpoint(
          '/test/set-email',
          { method: 'POST', body: z.object({ userId: z.string(), email: z.string() }) },
          async (ctx) => {
            await ctx.context.internalAdapter.updateUser(ctx.body.userId, { email: ctx.body.email });
            return ctx.json({ ok: true });
          },
        ),
      },
    },
  ],
});

function post(path: string, body: unknown, cookie?: string): Promise<Response> {
  return auth.handler(
    new Request(`${ORIGIN}/api/auth${path}`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', origin: ORIGIN, ...(cookie ? { cookie } : {}) },
      body: JSON.stringify(body),
    }),
  );
}

let n = 0;
async function signUp(extra: Row = {}): Promise<{ status: number; cookie: string; userId: string; email: string }> {
  const email = `member${++n}@example.com`;
  const res = await post('/sign-up/email', {
    email,
    password: 'correct-horse-battery',
    name: 'Member',
    image: '/images/social/default_avatar.png',
    ...extra,
  });
  const cookie = res.headers
    .getSetCookie()
    .map((c) => c.split(';')[0])
    .join('; ');
  const user = db.user!.find((u) => u.email === email);
  return { status: res.status, cookie, userId: String(user?.id ?? ''), email };
}

const userRow = (id: string) => db.user!.find((u) => u.id === id)!;

describe('handle and username are not writable through Better Auth', () => {
  it('refuses them on /update-user and leaves the row unchanged', async () => {
    const { cookie, userId } = await signUp();
    for (const body of [{ handle: 'admin' }, { username: 'admin' }, { name: 'Ok', handle: 'admin' }]) {
      const res = await post('/update-user', body, cookie);
      expect(res.status).toBe(400);
    }
    expect(userRow(userId).handle ?? null).toBeNull();
    expect(userRow(userId).username ?? null).toBeNull();
    expect(userRow(userId).name).toBe('Member');
  });

  it('refuses them on sign-up', async () => {
    expect((await signUp({ handle: 'admin' })).status).toBe(400);
    expect((await signUp({ username: 'rmhstudios' })).status).toBe(400);
    expect(db.user!.some((u) => u.handle === 'admin' || u.username === 'rmhstudios')).toBe(false);
  });

  it('refuses any other field /update-user would pass through', async () => {
    const { cookie } = await signUp();
    expect((await post('/update-user', { isAdmin: true }, cookie)).status).toBe(400);
    expect((await post('/update-user', { stripeCustomerId: 'cus_x' }, cookie)).status).toBe(400);
  });
});

describe('/update-user name and image', () => {
  it('still saves the display name the profile dialog syncs', async () => {
    const { cookie, userId } = await signUp();
    const res = await post('/update-user', { name: 'New name' }, cookie);
    expect(res.status).toBe(200);
    expect(userRow(userId).name).toBe('New name');
  });

  it('refuses an oversized or empty name', async () => {
    const { cookie, userId } = await signUp();
    expect((await post('/update-user', { name: 'x'.repeat(AUTH_NAME_MAX + 1) }, cookie)).status).toBe(400);
    expect((await post('/update-user', { name: '   ' }, cookie)).status).toBe(400);
    expect(userRow(userId).name).toBe('Member');
  });

  it('refuses a foreign or data: image, and accepts a site path or none', async () => {
    const { cookie, userId } = await signUp();
    for (const image of ['https://evil.test/a.png', `data:image/png;base64,${'A'.repeat(64)}`, '/images/../api/x', '//evil.test/a.png']) {
      expect((await post('/update-user', { image }, cookie)).status).toBe(400);
    }
    expect(userRow(userId).image).toBe('/images/social/default_avatar.png');
    expect((await post('/update-user', { image: null }, cookie)).status).toBe(200);
  });

  it('sign-up keeps working with the login page body, and refuses a foreign image or long name', async () => {
    expect((await signUp()).status).toBe(200);
    expect((await signUp({ image: undefined })).status).toBe(200);
    expect((await signUp({ image: 'https://evil.test/a.png' })).status).toBe(400);
    expect((await signUp({ name: 'x'.repeat(AUTH_NAME_MAX + 1) })).status).toBe(400);
  });
});

describe('a provider sign-in never changes the email', () => {
  const link = async (userId: string, accountId: string) => {
    const ctx = await auth.$context;
    await ctx.internalAdapter.createAccount({ userId, providerId: 'steam', accountId });
  };

  it('keeps the real address when a linked provider reports a different one (Steam placeholder)', async () => {
    const { userId, email } = await signUp();
    await link(userId, '76561198000000001');
    const res = await post('/steam/callback', {
      accountId: '76561198000000001',
      email: placeholderEmail('steam', '76561198000000001'),
      emailVerified: false,
      name: 'Steam name',
    });
    expect(await res.json()).toEqual({ error: null });
    expect(userRow(userId).email).toBe(email);
    // The name and avatar still follow the provider.
    expect(userRow(userId).name).toBe('Steam name');
  });

  it('keeps the address and its verification when a linked provider reports an attacker inbox', async () => {
    const { userId, email } = await signUp();
    await link(userId, 'attacker-account');
    const before = userRow(userId).emailVerified;
    await post('/steam/callback', {
      accountId: 'attacker-account',
      email: 'attacker@evil.test',
      emailVerified: true,
      name: 'Member',
    });
    expect(userRow(userId).email).toBe(email);
    expect(userRow(userId).emailVerified).toBe(before);
  });

  it('a provider confirming the same address still marks it verified', async () => {
    const { userId, email } = await signUp();
    await link(userId, 'same-address');
    expect(userRow(userId).emailVerified).toBe(false);
    await post('/steam/callback', { accountId: 'same-address', email, emailVerified: true, name: 'Member' });
    expect(userRow(userId).email).toBe(email);
    expect(userRow(userId).emailVerified).toBe(true);
  });

  it('leaves email writes on other paths alone', async () => {
    const { userId } = await signUp();
    await post('/test/set-email', { userId, email: 'moved@example.com' });
    expect(userRow(userId).email).toBe('moved@example.com');
  });
});

describe('isProviderSignIn / keepEmailOnSignIn', () => {
  it('covers the sign-in callbacks and nothing else', () => {
    for (const path of ['/callback/:id', '/steam/callback', '/sign-in/social', '/oauth2/callback/:providerId']) {
      expect(isProviderSignIn(path)).toBe(true);
    }
    for (const path of ['/change-email', '/verify-email', '/update-user', '/link-social', undefined]) {
      expect(isProviderSignIn(path)).toBe(false);
    }
  });

  it('touches only an update that carries an email', () => {
    expect(keepEmailOnSignIn({ emailVerified: true }, '/callback/:id')).toBeUndefined();
    expect(keepEmailOnSignIn({ email: 'a@b.test', name: 'x' }, '/change-email')).toBeUndefined();
    expect(keepEmailOnSignIn({ email: 'a@b.test', name: 'x' }, '/callback/:id')).toEqual({
      data: { email: undefined, emailVerified: undefined },
    });
  });
});
