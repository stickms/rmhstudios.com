/**
 * The installer (FR-1, FR-2): the synchronous checks, idle or first scroll, the session flag, the route re-check, the
 * `?flyover=on` override of a disabled row (V-24), and its size (O-16-9: under 700 B minified).
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { transformSync } from 'esbuild';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { routeAllowed } from '@/lib/flyover/boot-check';
import { FLYOVER_FAILED_KEY } from '@/lib/flyover/constants';
import { FLYOVER_SURFACES } from '@/lib/flyover/surfaces';

const bootFlyover = vi.fn(() => Promise.resolve());
vi.mock('../boot', () => ({ bootFlyover: () => bootFlyover() }));

interface Page {
  surface: boolean;
  appRoute: boolean;
  flyoverAttr: boolean;
  supports3d: boolean;
  failed: boolean;
  idle: boolean;
}

function stubPage(p: Partial<Page> = {}) {
  const page: Page = {
    surface: true,
    appRoute: false,
    flyoverAttr: false,
    supports3d: true,
    failed: false,
    idle: true,
    ...p,
  };
  const listeners = new Map<string, () => void>();
  const idleCallbacks: Array<() => void> = [];
  vi.stubGlobal('document', {
    documentElement: {
      hasAttribute: (n: string) => n === 'data-flyover' && page.flyoverAttr,
      classList: { contains: (c: string) => c === 'app-route' && page.appRoute },
    },
    querySelector: (s: string) => (s === '[data-flyover-surface]' && page.surface ? {} : null),
  });
  const win: Record<string, unknown> = {
    sessionStorage: { getItem: (k: string) => (k === FLYOVER_FAILED_KEY && page.failed ? '1' : null) },
    CSS: { supports: () => page.supports3d },
    addEventListener: (t: string, fn: () => void) => listeners.set(t, fn),
    removeEventListener: (t: string) => listeners.delete(t),
  };
  if (page.idle) win['requestIdleCallback'] = (fn: () => void) => idleCallbacks.push(fn);
  vi.stubGlobal('window', win);
  return { page, listeners, idleCallbacks };
}

const router = () => {
  const subscribers: Array<() => void> = [];
  return {
    subscribe: (_e: 'onResolved', fn: () => void) => subscribers.push(fn),
    resolve: () => subscribers.forEach((f) => f()),
  };
};

async function load() {
  vi.resetModules();
  // The bridge is module state: the installer and the test must share one instance.
  const { onFlyover } = await import('@/lib/flyover/bridge');
  const install = await import('../install');
  // Most cases are about the page after hydration: install, then the root route's hydration commit.
  const installFlyover = (r: Parameters<typeof install.installFlyover>[0]) => {
    install.installFlyover(r);
    install.flyoverHydrated();
  };
  return { installFlyover, onFlyover, install };
}
const flush = async () => {
  await vi.dynamicImportSettled();
  for (let i = 0; i < 4; i += 1) await Promise.resolve();
};

beforeEach(() => {
  bootFlyover.mockClear();
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('installFlyover', () => {
  it('loads the boot chunk once the page is idle, when a surface is on the page and 3D is supported', async () => {
    const s = stubPage();
    (await load()).installFlyover(router());
    expect(bootFlyover).not.toHaveBeenCalled();
    s.idleCallbacks[0]?.();
    await flush();
    expect(bootFlyover).toHaveBeenCalledTimes(1);
  });

  it('arms idle and scroll only after the hydration commit, so the engine never touches the shell React hydrates', async () => {
    const s = stubPage();
    const { install } = await load();
    install.installFlyover(router());
    // Before hydration nothing is armed: an idle beat while hydration waits for route chunks, or an early scroll,
    // loads nothing.
    expect(s.idleCallbacks).toHaveLength(0);
    expect(s.listeners.has('scroll')).toBe(false);
    vi.advanceTimersByTime(5000);
    await flush();
    expect(bootFlyover).not.toHaveBeenCalled();
    install.flyoverHydrated();
    expect(s.listeners.has('scroll')).toBe(true);
    s.idleCallbacks[0]?.();
    await flush();
    expect(bootFlyover).toHaveBeenCalledTimes(1);
  });

  it('the root route calls flyoverHydrated in its hydration effect, beside markDocumentHydrated', () => {
    const src = readFileSync(join(process.cwd(), 'app/routes/__root.tsx'), 'utf8');
    expect(src).toMatch(/markDocumentHydrated\(\);[\s\S]{0,200}flyoverHydrated\(\);/);
  });

  it('or on the first scroll, whichever comes first, and only once', async () => {
    const s = stubPage();
    (await load()).installFlyover(router());
    s.listeners.get('scroll')?.();
    s.idleCallbacks[0]?.();
    await flush();
    expect(bootFlyover).toHaveBeenCalledTimes(1);
  });

  it('falls back to a short timeout when there is no requestIdleCallback', async () => {
    const s = stubPage({ idle: false });
    (await load()).installFlyover(router());
    void s;
    vi.advanceTimersByTime(250);
    await flush();
    expect(bootFlyover).toHaveBeenCalledTimes(1);
  });

  it.each([
    ['html[data-flyover] is set (the setting is off, reduced motion or Still)', { flyoverAttr: true }],
    ['the route is a full-screen app', { appRoute: true }],
    ['no surface is on the page', { surface: false }],
    ['the browser lacks 3D transforms', { supports3d: false }],
    ['it failed earlier in this tab (the session flag)', { failed: true }],
  ] as Array<[string, Partial<Page>]>)('skips the import when %s', async (_name, page) => {
    const s = stubPage(page);
    (await load()).installFlyover(router());
    s.idleCallbacks[0]?.();
    await flush();
    expect(bootFlyover).not.toHaveBeenCalled();
  });

  it('tells the bridge on every route change, then re-checks once the new page has rendered', async () => {
    const s = stubPage({ surface: false });
    const r = router();
    const { installFlyover, onFlyover } = await load();
    installFlyover(r);
    s.idleCallbacks[0]?.();
    await flush();
    expect(bootFlyover).not.toHaveBeenCalled();
    const routes: unknown[] = [];
    const off = onFlyover('route', () => routes.push('route'));
    s.page.surface = true; // the next page has a marker
    r.resolve();
    expect(routes).toEqual(['route']);
    expect(bootFlyover).not.toHaveBeenCalled();
    vi.advanceTimersByTime(150);
    await flush();
    expect(bootFlyover).toHaveBeenCalledTimes(1);
    off();
  });

  it('a route change to a page that fails the checks loads nothing but still reaches the engine through the bridge', async () => {
    const s = stubPage();
    const r = router();
    const { installFlyover, onFlyover } = await load();
    installFlyover(r);
    s.idleCallbacks[0]?.();
    await flush();
    bootFlyover.mockClear();
    const routes: unknown[] = [];
    const off = onFlyover('route', () => routes.push(1));
    s.page.surface = false;
    r.resolve();
    vi.advanceTimersByTime(150);
    await flush();
    expect(routes).toEqual([1]);
    expect(bootFlyover).not.toHaveBeenCalled();
    off();
  });
});

describe('the surfaces check lives in boot, not on the critical path (V-24)', () => {
  it('a route without an enabled row does not boot, unless ?flyover=on forces it', () => {
    // Since 26 enabled the reading rows, every row in the table is enabled (the surface features each flipped theirs),
    // so a route with no row is the case that remains: it boots only when the QA override forces it.
    expect(FLYOVER_SURFACES.every((row) => row.enabled)).toBe(true);
    const page = '/terms';
    expect(routeAllowed(page, '')).toBe(false);
    expect(routeAllowed(page, '?flyover=on')).toBe(true);
    expect(routeAllowed(page, '?x=1&flyover=on')).toBe(true);
    expect(routeAllowed(page, '?flyover=off')).toBe(false);
    expect(routeAllowed(page, '?flyover=onward')).toBe(false);
    // An enabled row boots by default (the home feed, 06; a blog post, 26); ?flyover=off is eligibility's to refuse (03).
    expect(routeAllowed('/', '')).toBe(true);
    expect(routeAllowed('/blog/a-post', '')).toBe(true);
  });

  it('the installer imports nothing but the bridge', () => {
    const src = readFileSync(join(process.cwd(), 'components/flyover/install.ts'), 'utf8');
    const imports = [...src.matchAll(/^import .* from '([^']+)'/gm)].map((m) => m[1]);
    expect(imports).toEqual(['@/lib/flyover/bridge']);
  });

  it('uses the same failure-flag key the engine writes', () => {
    const src = readFileSync(join(process.cwd(), 'components/flyover/install.ts'), 'utf8');
    expect(src).toContain(`'${FLYOVER_FAILED_KEY}'`);
  });
});

describe('size (O-16-9)', () => {
  it('is under 700 B minified, bridge import left external', () => {
    const src = readFileSync(join(process.cwd(), 'components/flyover/install.ts'), 'utf8');
    const out = transformSync(src, { loader: 'ts', minify: true, format: 'esm', target: 'es2022' }).code;
    expect(Buffer.byteLength(out)).toBeLessThanOrEqual(700);
  });
});
