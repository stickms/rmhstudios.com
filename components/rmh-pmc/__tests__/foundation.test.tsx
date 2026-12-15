// @vitest-environment node
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { afterEach, describe, expect, it, vi } from 'vitest';

const direct = vi.hoisted(() => ({ on: false, cleanup: undefined as undefined | (() => void) }));
const revert = vi.hoisted(() => vi.fn());
const context = vi.hoisted(() => vi.fn());
const route = vi.hoisted(() => ({ pathname: '/rmh-pmc' }));

vi.mock('react', async (orig) => {
  const actual = await orig<typeof import('react')>();
  return {
    ...actual,
    default: actual,
    useRef: (v: unknown) => (direct.on ? { current: v } : actual.useRef(v)),
    useEffect: (fn: () => void | (() => void), deps?: unknown[]) => {
      if (direct.on) direct.cleanup = fn() as undefined | (() => void);
      else actual.useEffect(fn, deps);
    },
  };
});
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k,
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, className, ...rest }: { to: string; params?: Record<string, string>; children?: unknown; className?: string }) =>
    createElement(
      'a',
      { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? ''), className, 'aria-current': (rest as Record<string, string>)['aria-current'] },
      children as never,
    ),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: route.pathname } }),
  Outlet: () => null,
}));
vi.mock('../motion/gsap', () => ({
  gsap: { context },
  ScrollTrigger: {},
}));

const { RedactReveal } = await import('../motion/RedactReveal');
const { prefersReducedMotion } = await import('../motion/prefers');
const { useGsapScope } = await import('../motion/useGsapScope');
const { MEDIA } = await import('../media');
const { Footer, Nav } = await import('../shared');
const { BackgroundVideo } = await import('../motion/BackgroundVideo');

afterEach(() => {
  route.pathname = '/rmh-pmc';
  vi.unstubAllGlobals();
  direct.on = false;
  revert.mockReset();
  context.mockReset();
});

describe('RedactReveal', () => {
  it('renders every line as plain text with no bars in server HTML', () => {
    const html = renderToString(createElement(RedactReveal, { text: 'Peace through lethality.\nOrder through strength.' }));
    expect(html).toContain('Peace through lethality.');
    expect(html).toContain('Order through strength.');
    expect(html).not.toContain('rx-bar');
  });
});

describe('prefersReducedMotion', () => {
  it('is false when window is undefined', () => {
    expect(typeof window).toBe('undefined');
    expect(prefersReducedMotion()).toBe(false);
  });
  it('follows the site Still setting, never the system preference', () => {
    vi.stubGlobal('window', { matchMedia: () => ({ matches: true }) });
    vi.stubGlobal('document', { documentElement: { getAttribute: () => null } });
    expect(prefersReducedMotion()).toBe(false);
    vi.stubGlobal('document', {
      documentElement: { getAttribute: (n: string) => (n === 'data-jelly-motion' ? 'still' : null) },
    });
    expect(prefersReducedMotion()).toBe(true);
  });
});

describe('useGsapScope', () => {
  it('runs gsap.context and reverts it on unmount', () => {
    context.mockReturnValue({ revert });
    direct.on = true;
    const setup = vi.fn();
    useGsapScope(setup);
    expect(context).toHaveBeenCalledTimes(1);
    expect(revert).not.toHaveBeenCalled();
    direct.cleanup?.();
    expect(revert).toHaveBeenCalledTimes(1);
  });
});

describe('MEDIA manifest', () => {
  it('gives every entry a poster under /rmh-pmc/media/ and an alt key', () => {
    const entries = Object.entries(MEDIA);
    expect(entries.length).toBeGreaterThanOrEqual(27);
    for (const [id, m] of entries) {
      expect(m.poster, id).toMatch(/^\/rmh-pmc\/media\/.+\.jpg$/);
      if (m.video) expect(m.video, id).toMatch(/^\/rmh-pmc\/media\/.+\.mp4$/);
      expect(m.alt.key, id).toBeTruthy();
      expect(m.alt.default, id).toBeTruthy();
      if (m.video) {
        expect(m.posterAlt?.key, id).toBeTruthy();
        expect(m.posterAlt?.default, id).toBeTruthy();
      } else {
        expect(m.posterAlt, id).toBeUndefined();
      }
    }
    for (const m of entries.map(([, e]) => e)) {
      for (const f of [m.poster, m.video].filter(Boolean) as string[]) {
        expect(existsSync(join(process.cwd(), 'public', f)), f).toBe(true);
      }
    }
    for (const id of ['pg-home-band', 'pg-contact-band', 'op-exodus']) expect(MEDIA).toHaveProperty(id);
  });
});

describe('Footer', () => {
  it('carries the company line and no fiction notice in server HTML', () => {
    const html = renderToString(createElement(Footer));
    expect(html).toContain('Peace through lethality.');
    expect(html).not.toContain('work of fiction');
    expect(html).toContain('/rmh-pmc/capabilities/special-operations');
    expect(html).toContain('href="/rmh-pmc/operations"');
    expect(html).not.toContain('href="/rmh-pmc/newsroom"');
  });
  it('lights the brand name in the company line, glyph by glyph, and draws no separate wordmark', () => {
    const html = renderToString(createElement(Footer));
    expect(html.match(/class="footer-brand-glyph"/g)).toHaveLength(6);
    // One copy of the name, as real text: no hidden duplicate for copy, find or a screen reader to trip on.
    const line = html.match(/<p class="t-section footer-line">(.*?)<\/p>/)?.[1] ?? '';
    expect(line.replace(/<[^>]+>/g, '').replace(/<!-- -->/g, '')).toBe('Peace through lethality. Order through strength. RMH PMC.');
    expect(line).not.toContain('aria-hidden');
    expect(html).not.toContain('class="wordmark"');
  });
});

describe('Nav', () => {
  it('leads with a back link to RMH Studios in server HTML', () => {
    const html = renderToString(createElement(Nav));
    expect(html).toContain('class="nav-back"');
    expect(html).toContain('href="/"');
    expect(html).toContain('RMH Studios');
  });
  it('marks Operations current on an article, which keeps its newsroom address', () => {
    route.pathname = '/rmh-pmc/newsroom/some-statement';
    const html = renderToString(createElement(Nav));
    expect(html).toMatch(/href="\/rmh-pmc\/operations"[^>]*aria-current="page"/);
  });
});

describe('BackgroundVideo', () => {
  it('labels the frame with the video alt and no poster alt text duplicated', () => {
    const html = renderToString(createElement(BackgroundVideo, { media: 'pg-home-hero' }));
    expect(html).toContain('aria-label="A city at night from a drone, in black and white"');
    expect(html).toContain('<video');
  });
  it('a paused video does not autoplay or preload', () => {
    const html = renderToString(createElement(BackgroundVideo, { media: 'pg-home-hero', paused: true }));
    expect(html).toContain('preload="none"');
    expect(html).not.toMatch(/autoplay/i);
  });
});
