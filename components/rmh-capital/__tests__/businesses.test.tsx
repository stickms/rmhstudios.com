// @vitest-environment node
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

const pathname = vi.hoisted(() => ({ value: '/rmh-capital/businesses' }));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) => {
      let out = o?.defaultValue ?? _k;
      for (const [k, v] of Object.entries(o ?? {})) out = out.replaceAll(`{{${k}}}`, String(v));
      return out;
    },
    i18n: { language: 'en' },
  }),
}));

interface MockLinkProps {
  to: string;
  params?: Record<string, string>;
  children?: ReactNode;
  [attr: string]: unknown;
}
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    ({ to, params, search: _s, hash: _h, viewTransition: _vt, activeProps: _ap, ...rest }: MockLinkProps) =>
      createElement(Comp, { ...rest, href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: pathname.value } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: Layout } = await import('../Layout');
const { default: Journey } = await import('../Journey');
const { getBusiness } = await import('../content/businesses');
const { BUSINESS_IDS } = await import('@/lib/rmh-capital/ids');
const { cameraOnRibbon, OVERHANG, rideStation, spanDistance, STEP } = await import('../scene/arc/ribbon-math');
const { ArcStill } = await import('../scene/arc/ArcStill');

const t = (_k: string, o: { defaultValue: string; [k: string]: unknown }) => o.defaultValue;
const STAGES = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
] as const;

const text = (s: string) =>
  s
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ');

function render() {
  pathname.value = '/rmh-capital/businesses';
  const out = renderToString(createElement(Layout, null, createElement(Journey, { chapter: 'businesses' })));
  const from = out.indexOf('data-rc-chapter="businesses"');
  const to = out.indexOf('data-rc-chapter="deals"');
  return { out, chapter: out.slice(from, to) };
}

describe('the businesses chapter', () => {
  it('says its statement once, in ink, with the arc paragraph as plain text under it', () => {
    const { out, chapter } = render();
    expect(text(out).split('Six businesses. One continuous relationship.').length - 1).toBe(1);
    expect(chapter).toMatch(/<h2 id="rc-bizs-title" class="rc-shift rc-ink rc-t-display[^"]*"/);
    // "From the first cheque to the last sale." is the paragraph's first sentence, not a heading.
    expect(text(out).split('From the first cheque to the last sale.').length - 1).toBe(1);
    expect(chapter).toMatch(/<p class="rc-t-body rc-bizs-lede"><strong>From the first cheque to the last sale\.<\/strong>/);
    // The old closing panel and its contact button are gone.
    expect(text(out)).not.toContain('The advantage is in the connections.');
    expect(chapter).not.toContain('href="/rmh-capital/contact"');
  });

  it('is a lead and one scenes stack, "Our businesses", whose six items are the businesses in arc order', () => {
    const { chapter } = render();
    expect(chapter.match(/data-rc-panel=""/g)?.length).toBe(2);
    expect(chapter.match(/data-rc-stack="/g)?.length).toBe(1);
    expect(chapter).toMatch(/<section id="our-businesses" class="rc-panel rc-stack rc-stack--scenes[^"]*"/);
    expect(chapter).toContain('data-tick="Our businesses"');
    expect(chapter).toMatch(/<h2 id="rc-bizs-stack-title"[^>]*>Our businesses</);
    const ids = [...chapter.matchAll(/<article id="([^"]+)" class="rc-stack-item[^"]*" data-rc-item=""/g)].map((m) => m[1]);
    expect(ids).toEqual([...STAGES]);
    expect([...STAGES].sort()).toEqual([...BUSINESS_IDS].sort());
    // The index names the businesses, linking to the items the old #hash links name.
    const index = chapter.slice(chapter.indexOf('rc-stack-index'));
    for (const id of STAGES) {
      const b = getBusiness(t, id);
      expect(index).toContain(`<a href="#${id}" class="rc-stack-link">${b.name}</a>`);
      expect(chapter).toMatch(new RegExp(`<article id="${id}"[^>]*data-tick="${b.name}"`));
    }
    // The company arc rides the stack in its aside, with its still in the server HTML.
    const aside = chapter.slice(chapter.indexOf('rc-stack-aside'), chapter.indexOf('rc-stack-window'));
    expect(aside).toContain('data-rc-scene="arc"');
    expect(aside).toContain('rc-arc-still');
  });

  it('gives each business its name, alias, one line, offer, picture and one link to its page', () => {
    const { out, chapter } = render();
    for (const id of STAGES) {
      const b = getBusiness(t, id);
      const from = chapter.indexOf(`<article id="${id}"`);
      const item = chapter.slice(from, chapter.indexOf('</article>', from));
      expect(item).toMatch(new RegExp(`<h3 id="rc-bizs-name-${id}"[^>]*>${b.name}</h3>`));
      if (b.alias) expect(item).toContain(b.alias);
      expect(text(item)).toContain(text(b.short).trim());
      for (const c of b.capabilities) expect(text(item)).toContain(text(c.name).trim());
      expect(item).toContain(`src="/rmh-capital/plates/gen-${id}-1024.webp"`);
      expect(item).toMatch(/<img [^>]*alt="[^"]{20,}"/);
      expect(item.match(/<a [^>]*href="[^"]*"/g)).toEqual([expect.stringContaining(`href="/rmh-capital/businesses/${id}"`)]);
      expect(text(item)).toContain(`Open ${b.name}`);
      // The view-transition name is on the name, once in the whole journey.
      expect(item).toMatch(new RegExp(`<h3 [^>]*style="view-transition-name:rc-biz-${id}"`));
      expect(out.match(new RegExp(`view-transition-name:rc-biz-${id}[;"]`, 'g'))?.length).toBe(1);
    }
    // No caption or credit line under a picture, and no satire notice in the chapter.
    expect(chapter).not.toContain('figcaption');
    expect(chapter).not.toContain('rc-notice');
  });
});

describe('the arc riding a pinned aside', () => {
  it('frames the same stretch of ribbon whatever the host shape', () => {
    // Visible width at the target is proportional to distance times aspect: constant across shapes.
    const wide = spanDistance(3.2, 2.2);
    const tall = spanDistance(3.2, 1.2);
    expect(wide * 2.2).toBeCloseTo(tall * 1.2, 6);
    expect(spanDistance(3.2, 1.5)).toBeGreaterThan(spanDistance(2, 1.5));
    expect(spanDistance(0.01, 50)).toBe(0.6);
    expect(Number.isFinite(spanDistance(Number.NaN, 0))).toBe(true);
    expect(STEP).toBeGreaterThan(0);
  });

  it('rides the station at any distance when the overview blend is 0', () => {
    const near = cameraOnRibbon(0.6, 6, 1);
    const far = cameraOnRibbon(0.6, 6, 2.4, 0);
    expect(far.target).toEqual(near.target);
    expect(far.position[2]).toBeGreaterThan(near.position[2]);
  });

  it('stops panning short of the ends of the paper, so the host never shows ground past the ribbon', () => {
    // Mid-run it looks a little ahead of the station.
    expect(rideStation(2, 6, 3.2)).toBeCloseTo(2.35, 6);
    // At the ends the view holds and the station moves off centre, the paper still running into both fades.
    const half = (3.2 / 2) * 0.85;
    expect(rideStation(5, 6, 3.2)).toBeCloseTo(5 + OVERHANG - half, 6);
    expect(rideStation(0, 6, 3.2)).toBeCloseTo(-OVERHANG + half, 6);
    // Without a span it keeps the older ride.
    expect(rideStation(5, 6)).toBeCloseTo(5.35, 6);
    // The live camera and the still agree: the last station's target is the held point.
    const end = cameraOnRibbon(1, 6, 1, 0, 3.2);
    const held = cameraOnRibbon((5 + OVERHANG - half) / 5 - 0.35 / 5, 6, 1, 0);
    expect(end.target[0]).toBeCloseTo(held.target[0], 6);
  });

  it('crops the still to the ridden stretch, the current station raised', () => {
    const whole = renderToString(createElement(ArcStill, { current: 3 }));
    const cropped = renderToString(createElement(ArcStill, { current: 3, span: 3.2 }));
    expect(whole).toContain('viewBox="0 0 600 170"');
    expect(cropped).toContain('preserveAspectRatio="xMidYMid slice"');
    const box = /viewBox="([-\d.]+) [-\d.]+ ([\d.]+) [\d.]+"/.exec(cropped)!;
    expect(Number(box[2])).toBeLessThan(600);
    // Moving the current station moves the view along the ribbon.
    const later = /viewBox="([-\d.]+)/.exec(renderToString(createElement(ArcStill, { current: 5, span: 3.2 })))!;
    expect(Number(later[1])).toBeGreaterThan(Number(box[1]));
  });
});
