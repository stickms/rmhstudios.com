/**
 * "Flyover" preference (Sprint 16, 03; O-16-1, O-16-2, O-16-3): `on` (default) | `off`.
 *
 * Drives the real `PUT /api/preferences/appearance` handler (auth and Prisma mocked, the fake client schema-checked),
 * then checks that the value list, the zod schema, the account seed, the store, the DOM applier and the generated
 * pre-paint script all agree.
 *
 * Contract: the localStorage key `rmh-flyover` holds the SETTING only, `off`, absent for On (never written because of
 * reduced motion or Globe motion Still). `html[data-flyover='off']` means "off before the first paint" (the setting
 * is Off, OR the OS asks for reduced motion, OR Globe motion is Still) and exists only then.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const { getSession, upsert, findUnique } = vi.hoisted(() => ({
  getSession: vi.fn(),
  upsert: vi.fn(),
  findUnique: vi.fn(),
}));
vi.mock('@/lib/auth', () => ({
  auth: {
    api: {
      getSession: (...a: unknown[]) => getSession(...a),
    },
  },
}));
vi.mock('@/lib/prisma.server', async () => ({
  prisma: (await import('@/lib/db/query-shape')).shapeChecked({
    appearancePreference: { upsert, findUnique },
  }),
}));

import { route as Route } from '@/lib/preferences/api/preferences.appearance.server';
import {
  FLYOVER_LEVELS,
  DEFAULT_FLYOVER,
  FLYOVER_KEY,
  isFlyoverSetting,
  resolveFlyoverSetting,
  flyoverOffBeforePaint,
  applyFlyover,
} from '@/lib/appearance/prefs';
import { appearanceComfortSchema } from '@/lib/appearance/prefs-schema';
import { accountAppearanceSeed } from '@/lib/appearance/account-seed';
import { assertJsonSafe } from '@/lib/db/query-shape';
import { useThemeStore } from '@/stores/themeStore';
import { runPrepaint } from './prepaint-harness';

type Handler = (ctx: { params: object; request: Request }) => Promise<Response>;
const handlers = handlersOf<Handler>(Route);

const put = (body: unknown) =>
  handlers.PUT({
    params: {},
    request: new Request('https://rmhstudios.com/api/preferences/appearance', {
      method: 'PUT',
      headers: {
        'content-type': 'application/json',
        'cf-connecting-ip': `${Math.random()}`,
        // defineHandler skips Better Auth for cookie-less callers.
        cookie: 'better-auth.session_token=abc',
      },
      body: JSON.stringify(body),
    }),
  });

const get = () =>
  handlers.GET({
    params: {},
    request: new Request('https://rmhstudios.com/api/preferences/appearance', {
      headers: { cookie: 'better-auth.session_token=abc' },
    }),
  });

beforeEach(() => {
  getSession.mockReset();
  getSession.mockResolvedValue({ user: { id: 'u1', name: 'Ada', isAdmin: false } });
  upsert.mockReset();
  upsert.mockImplementation(async ({ update }: { update: Record<string, unknown> }) => ({
    userId: 'u1',
    style: null,
    accent: null,
    flyover: update.flyover ?? null,
  }));
  findUnique.mockReset();
});

describe('PUT /api/preferences/appearance flyover', () => {
  it('has exactly the two values, On first, and the key the engine names', () => {
    expect([...FLYOVER_LEVELS]).toEqual(['on', 'off']);
    expect(DEFAULT_FLYOVER).toBe('on');
    expect(FLYOVER_KEY).toBe('rmh-flyover');
  });

  it.each([...FLYOVER_LEVELS])('accepts %s and stores it', async (value) => {
    const res = await put({ flyover: value });
    expect(res.status).toBe(200);
    expect(upsert.mock.calls[0][0].update.flyover).toBe(value);
    expect(upsert.mock.calls[0][0].create.flyover).toBe(value);
    const body = await res.json();
    assertJsonSafe(body);
    expect(body).toMatchObject({ flyover: value });
  });

  it('accepts null (clears back to the default)', async () => {
    const res = await put({ flyover: null });
    expect(res.status).toBe(200);
    expect(upsert.mock.calls[0][0].update.flyover).toBeNull();
  });

  it('leaves the column untouched when omitted, and never revives reduceMotion', async () => {
    const res = await put({ reduceMotion: true });
    expect(res.status).toBe(200);
    const { create, update } = upsert.mock.calls[0][0];
    expect('flyover' in update).toBe(false);
    expect('reduceMotion' in update).toBe(false);
    expect('reduceMotion' in create).toBe(false);
  });

  it.each([['ON'], ['reduce'], ['lively'], [''], [1], [true], [['off']]])(
    'rejects %j with 400 and never writes',
    async (value) => {
      const res = await put({ flyover: value });
      expect(res.status).toBe(400);
      expect(upsert).not.toHaveBeenCalled();
    },
  );

  it('requires a session', async () => {
    getSession.mockResolvedValue(null);
    const res = await put({ flyover: 'off' });
    expect(res.status).toBe(401);
    expect(upsert).not.toHaveBeenCalled();
  });

  it('GET reports null for an absent row or column and the stored value otherwise', async () => {
    findUnique.mockResolvedValue(null);
    const none = await (await get()).json();
    assertJsonSafe(none);
    expect(none).toMatchObject({ flyover: null });
    findUnique.mockResolvedValue({ userId: 'u1', flyover: null });
    await expect((await get()).json()).resolves.toMatchObject({ flyover: null });
    findUnique.mockResolvedValue({ userId: 'u1', flyover: 'off' });
    await expect((await get()).json()).resolves.toMatchObject({ flyover: 'off' });
  });

  it('the shared schema agrees with the value list', () => {
    for (const v of FLYOVER_LEVELS) expect(appearanceComfortSchema.safeParse({ flyover: v }).success).toBe(true);
    expect(appearanceComfortSchema.safeParse({ flyover: null }).success).toBe(true);
    expect(appearanceComfortSchema.safeParse({ flyover: 'nope' }).success).toBe(false);
  });
});

describe('flyover resolution, store, seed and applier', () => {
  it('an absent or unknown value resolves to On, never an error', () => {
    expect(resolveFlyoverSetting(null)).toBe('on');
    expect(resolveFlyoverSetting(undefined)).toBe('on');
    expect(resolveFlyoverSetting('wobble')).toBe('on');
    expect(resolveFlyoverSetting('off')).toBe('off');
    expect(isFlyoverSetting('off')).toBe(true);
    expect(isFlyoverSetting('lively')).toBe(false);
  });

  it('the store starts On and holds what is set; an unknown value resolves to On', () => {
    const st = useThemeStore.getState();
    expect(st.flyover).toBe('on');
    st.setFlyover('off');
    expect(useThemeStore.getState().flyover).toBe('off');
    st.setFlyover('bogus' as never);
    expect(useThemeStore.getState().flyover).toBe('on');
  });

  it('the account seed writes Off, clears On, and skips null and unknown', () => {
    expect(accountAppearanceSeed({ flyover: 'off' })).toEqual({ 'rmh-flyover': 'off' });
    expect(accountAppearanceSeed({ flyover: 'on' })).toEqual({ 'rmh-flyover': null });
    expect(accountAppearanceSeed({ flyover: null })).not.toHaveProperty('rmh-flyover');
    expect(accountAppearanceSeed({ flyover: 'bogus' })).not.toHaveProperty('rmh-flyover');
  });

  it('off before paint is the setting, reduced motion or Still, and nothing else', () => {
    const off = (setting: 'on' | 'off', reducedMotion: boolean, still: boolean) =>
      flyoverOffBeforePaint({ setting, reducedMotion, still });
    expect(off('on', false, false)).toBe(false);
    expect(off('off', false, false)).toBe(true);
    expect(off('on', true, false)).toBe(true);
    expect(off('on', false, true)).toBe(true);
    expect(off('off', true, true)).toBe(true);
  });

  it('the applier sets the attribute only when off, and removes it otherwise', () => {
    const attrs = new Map<string, string>();
    const html = {
      setAttribute: (k: string, v: string) => void attrs.set(k, v),
      removeAttribute: (k: string) => void attrs.delete(k),
    } as unknown as HTMLElement;
    applyFlyover(html, true);
    expect(attrs.get('data-flyover')).toBe('off');
    applyFlyover(html, false);
    expect(attrs.has('data-flyover')).toBe(false);
  });

  it('the pre-paint script stamps off for the setting, reduced motion and Still, and only then', () => {
    // Runs the GENERATED pre-paint code (lib/prepaint/generated.ts).
    expect(runPrepaint().attrs.has('data-flyover')).toBe(false);
    expect(runPrepaint({ storage: { 'rmh-flyover': 'off' } }).attrs.get('data-flyover')).toBe('off');
    expect(runPrepaint({ storage: { 'rmh-flyover': 'bogus' } }).attrs.has('data-flyover')).toBe(false);
    expect(runPrepaint({ reducedMotion: true }).attrs.get('data-flyover')).toBe('off');
    expect(runPrepaint({ reducedMotion: false }).attrs.has('data-flyover')).toBe(false);
    // Globe motion Still is stamped by the theme step just before this one.
    expect(runPrepaint({ storage: { 'rmh-jelly-motion': 'still' } }).attrs.get('data-flyover')).toBe('off');
  });

  it('the pre-paint script never writes the key because of reduced motion or Still', () => {
    const run = runPrepaint({ reducedMotion: true, storage: { 'rmh-jelly-motion': 'still' } });
    expect(run.setItemCalls.some(([k]) => k === 'rmh-flyover')).toBe(false);
    expect(run.stored.has('rmh-flyover')).toBe(false);
  });

  it('the account seed reaches the pre-paint step (a member on a new device)', async () => {
    const { buildPrepaintConfig } = await import('@/lib/prepaint/config');
    const run = runPrepaint({ config: buildPrepaintConfig({ seed: accountAppearanceSeed({ flyover: 'off' }) }) });
    expect(run.attrs.get('data-flyover')).toBe('off');
    expect(run.stored.get('rmh-flyover')).toBe('off');
  });

  it('round-trips through the localStorage cache key (signed-out path)', () => {
    const mem = new Map<string, string>();
    const ls = {
      getItem: (k: string) => mem.get(k) ?? null,
      setItem: (k: string, v: string) => void mem.set(k, v),
      removeItem: (k: string) => void mem.delete(k),
    };
    // What Providers does: write Off, remove On, hydrate on boot.
    const write = (v: string) => (v !== DEFAULT_FLYOVER ? ls.setItem(FLYOVER_KEY, v) : ls.removeItem(FLYOVER_KEY));
    for (const v of FLYOVER_LEVELS) {
      write(v);
      expect(resolveFlyoverSetting(ls.getItem(FLYOVER_KEY))).toBe(v);
    }
    write(DEFAULT_FLYOVER);
    expect(ls.getItem(FLYOVER_KEY)).toBeNull();
  });
});
