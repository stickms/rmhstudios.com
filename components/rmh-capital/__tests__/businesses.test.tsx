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
const { arcSegment } = await import('../ui/arc-math');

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
  it('is titled "Our businesses", once, in ink, in the first panel, with no lede and no stranded lead screen', () => {
    const { out, chapter } = render();
    expect(text(out).split('Our businesses').length - 1).toBe(1);
    expect(chapter).toMatch(/<h2 id="rc-bizs-title" class="rc-shift rc-ink rc-t-section"/);
    // The title is inside the first business's panel, so no screen is only a heading.
    const first = chapter.slice(chapter.indexOf('<section id="venture-capital"'), chapter.indexOf('<section id="corporate-banking"'));
    expect(first).toContain('id="rc-bizs-title"');
    expect(chapter).not.toContain('rc-bizs-lead');
    // The old statement, lede and platform close are gone.
    expect(text(out)).not.toContain('From the first check to the final sale.');
    expect(text(out)).not.toContain('How the six businesses work as one firm.');
    expect(chapter).not.toContain('rc-bizs-end');
    expect(chapter).not.toContain('<strong>');
    expect(chapter).not.toContain('href="/rmh-capital/contact"');
    expect(chapter).not.toContain('href="/rmh-capital/platform"');
  });

  it('is six side-by-side panels, one per business in arc order, and nothing else: no stack, no 3D ribbon, no end dot', () => {
    const { out, chapter } = render();
    expect(chapter.match(/data-rc-panel=""/g)?.length).toBe(6);
    expect(chapter).not.toContain('data-rc-stack');
    expect(chapter).not.toContain('rc-stack');
    expect(chapter).not.toContain('data-rc-scene');
    expect(chapter).not.toContain('rc-arc-still');
    expect(chapter).not.toContain('data-arc-end');
    expect(out).toMatch(/<div class="rc-chapter rc-tone-paper rc-bizs" data-rc-chapter="businesses"/);
    const ids = [...chapter.matchAll(/<section id="([^"]+)" class="rc-panel rc-panel--auto rc-tone-paper rc-bizs-item"/g)].map((m) => m[1]);
    expect(ids).toEqual([...STAGES]);
    expect([...STAGES].sort()).toEqual([...BUSINESS_IDS].sort());
    for (const [i, id] of STAGES.entries()) {
      const b = getBusiness(t, id);
      // Read out by its place on the axis, resting with its start at the screen's edge. A desktop screen holds three
      // businesses, so only the first and the fourth are stops (a phone makes every panel one, after hydration).
      const stop = i % 3 === 0 ? ' data-stop="1"' : '';
      expect(chapter).toMatch(new RegExp(`<section id="${id}"[^>]*data-tick="${b.name}" data-x="${i}"${stop} data-rc-rest="edge"`));
      if (i % 3 !== 0) expect(chapter).not.toMatch(new RegExp(`<section id="${id}"[^>]*data-stop`));
    }
  });

  it('draws one line across the six panels: a segment and a station in each, a drop to the picture, and one ball', () => {
    const { chapter } = render();
    expect(chapter.match(/class="rc-arc"/g)).toHaveLength(6);
    expect(chapter.match(/data-arc-dot="\d"/g)).toHaveLength(6);
    expect(chapter.match(/class="rc-arc-drop"/g)).toHaveLength(6);
    expect(chapter.match(/class="rc-arc-ball"/g)).toHaveLength(1);
    // Five segments join six stations. Every panel but the first redraws the end of the one before it (its tail), and
    // the last panel draws no segment of its own: the line ends on its station.
    expect(chapter.match(/rc-arc-line--tail/g)).toHaveLength(5);
    expect(chapter.match(/data-arc-ink="\d"/g)).toHaveLength(10);
    expect(chapter.match(/class="rc-arc-line"/g)).toHaveLength(5);
    // The server's line is the arc's own path and the ball starts at the first station.
    expect(chapter).toContain(`d="${arcSegment(0, 5)}"`);
    expect(chapter).toContain('stroke="url(#rc-arc-');
    const first = chapter.slice(chapter.indexOf('<section id="venture-capital"'), chapter.indexOf('<section id="corporate-banking"'));
    expect(first).toContain('class="rc-arc-ball"');
    expect(first).toMatch(/data-arc-dot="0" data-on=""/);
    expect(chapter).not.toMatch(/data-arc-dot="1" data-on/);
    const lastPanel = chapter.slice(chapter.indexOf('<section id="private-equity"'));
    expect(lastPanel).toContain('rc-arc-line--tail');
    expect(lastPanel).not.toMatch(/class="rc-arc-line"/);
    // The line is decoration: hidden from assistive tech.
    expect(chapter.match(/<span class="rc-arc" style="[^"]*" aria-hidden="true">/g)).toHaveLength(6);
  });

  it('gives each business the same four things: picture, name, one line (carrying the brand) and one link to its page', () => {
    const { out, chapter } = render();
    for (const id of STAGES) {
      const b = getBusiness(t, id);
      const from = chapter.indexOf(`<section id="${id}"`);
      const item = chapter.slice(from, chapter.indexOf('</section>', from));
      expect(item).toMatch(new RegExp(`<h3 id="rc-bizs-name-${id}"[^>]*>${b.name}</h3>`));
      // One line only: the brand is in it, and there is no separate brand line.
      expect(text(item)).toContain(text(b.short).trim());
      expect(item).not.toContain('rc-bizs-alias');
      if (b.alias) expect(text(item).split(b.alias).length - 1).toBe(1);
      for (const c of b.capabilities) expect(text(item)).not.toContain(text(c.name).trim());
      expect(item).not.toContain('<ul');
      expect(text(b.short).trim().split(' ').length).toBeLessThanOrEqual(14);
      // The business's own plate, painted at once (never lazy): the pictures are always there while the tape moves.
      expect(item).toContain(`src="/rmh-capital/plates/gen-${id}-1024.webp"`);
      expect(item).toMatch(/<img [^>]*alt="[^"]{20,}"/);
      expect(item).toMatch(/<img [^>]*loading="eager"/);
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

describe('the 3D arc ribbon (used by the status page, no longer in this chapter)', () => {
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
