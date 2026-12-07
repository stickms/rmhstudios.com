// @vitest-environment node
import { readFileSync, statSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  CAPABILITY_HEADS,
  CAPABILITY_IDS,
  DEEPLINK_PAGES,
  DEEPLINK_ROUTED_PAGES,
  HOME_HEAD,
  LEGACY_REDIRECTS,
  PAGE_HEADS,
  REGION_HEADS,
  REGION_IDS,
  isCapabilityId,
  isDeeplinkPage,
  isRegionId,
} from '@/lib/deeplink/site';
import { deeplinkSitemapRoutes } from '@/lib/deeplink/sitemap';
import { CAP_PALETTE, REGION_ACCENT } from '@/lib/deeplink/palette';
import { PLATES, REGION_MARKS, roman } from '../data/chart';

const root = new URL('../../../', import.meta.url);

describe('the page registry', () => {
  it('sends every address of the retired site to a live page', () => {
    for (const [from, to] of Object.entries(LEGACY_REDIRECTS)) {
      expect(isDeeplinkPage(from), from).toBe(false);
      const m = /^\/deeplink(?:\/(capabilities|atlas)?\/?([^/]+))?$/.exec(to);
      expect(m, to).not.toBeNull();
      if (!m![2]) continue;
      if (m![1] === 'capabilities') expect(isCapabilityId(m![2]), to).toBe(true);
      else if (m![1] === 'atlas') expect(isRegionId(m![2]), to).toBe(true);
      else expect(isDeeplinkPage(m![2]), to).toBe(true);
    }
    for (const old of ['foundation-models', 'agents-rl', 'ai-for-science', 'safety-alignment', 'life-sciences', 'energy-climate', 'mathematics', 'frontier-safety', 'alignment']) {
      expect(LEGACY_REDIRECTS[old], old).toBeDefined();
    }
  });

  it('gives every page its own title and description', () => {
    const heads = [HOME_HEAD, ...DEEPLINK_PAGES.map((p) => PAGE_HEADS[p]), ...CAPABILITY_IDS.map((c) => CAPABILITY_HEADS[c]), ...REGION_IDS.map((r) => REGION_HEADS[r])];
    const titles = heads.map((h) => h.title);
    expect(new Set(titles).size).toBe(titles.length);
    for (const h of heads) {
      expect(h.description.length, h.title).toBeGreaterThan(50);
      expect(h.description.length, h.title).toBeLessThanOrEqual(170);
    }
  });

  it('lists every page in the sitemap once', () => {
    const locs = deeplinkSitemapRoutes().map((r) => r.loc);
    expect(new Set(locs).size).toBe(locs.length);
    expect(locs).toHaveLength(DEEPLINK_PAGES.length - DEEPLINK_ROUTED_PAGES.length + CAPABILITY_IDS.length + REGION_IDS.length);
  });

  it('remounts parameterised pages per param, so their scroll scenes are rebuilt', () => {
    const cap = readFileSync(new URL('app/routes/deeplink/capabilities/$id.tsx', root), 'utf8');
    const reg = readFileSync(new URL('app/routes/deeplink/atlas/$region.tsx', root), 'utf8');
    const page = readFileSync(new URL('app/routes/deeplink.$page.tsx', root), 'utf8');
    expect(cap).toMatch(/<CapabilityPage key=\{id\}/);
    expect(reg).toMatch(/<RegionPage key=\{region\}/);
    expect(page).toMatch(/<DeeplinkPageView key=\{page\}/);
  });
});

/** WCAG 2 contrast ratio of two #rrggbb colours. */
const lum = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
};
const ratio = (a: string, b: string) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
};

describe('the per-page palettes', () => {
  it('prints every protocol paper with ink, muted text and an accent at 4.5:1 or better', () => {
    for (const id of CAPABILITY_IDS) {
      const p = CAP_PALETTE[id];
      expect(ratio(p.ink, p.bg), `${id} ink`).toBeGreaterThanOrEqual(4.5);
      expect(ratio(p.mute, p.bg), `${id} muted`).toBeGreaterThanOrEqual(4.5);
      expect(ratio(p.accent, p.bg), `${id} accent`).toBeGreaterThanOrEqual(4.5);
      expect(ratio('#ffffff', p.accent), `${id} critical label`).toBeGreaterThanOrEqual(4.5);
    }
  });
  it('lights every atlas plate in an accent that reads on its own dark ground', () => {
    for (const id of REGION_IDS) {
      // The plate's ground is the base mixed 8% toward the accent; the base itself is the lighter bound.
      expect(ratio(REGION_ACCENT[id], '#202227'), id).toBeGreaterThanOrEqual(4.5);
    }
  });
});

describe('the engraved plates', () => {
  it('ships both plates and places every region on one of them, inside its frame', () => {
    for (const view of ['lateral', 'medial'] as const) {
      expect(statSync(new URL(`public${PLATES[view].src}`, root)).size).toBeGreaterThan(10_000);
    }
    expect(Object.keys(REGION_MARKS).sort()).toEqual([...REGION_IDS].sort());
    for (const id of REGION_IDS) {
      const m = REGION_MARKS[id];
      const g = PLATES[m.view];
      expect(m.x, id).toBeGreaterThan(0);
      expect(m.x, id).toBeLessThan(g.w);
      expect(m.y, id).toBeGreaterThan(0);
      expect(m.y, id).toBeLessThan(g.h);
    }
  });
  it('draws the structures the plate cannot show as deep, and keeps the two deep ones on the medial plate', () => {
    expect(REGION_MARKS.hippocampus.view).toBe('medial');
    expect(REGION_MARKS.thalamus.view).toBe('medial');
    expect(REGION_MARKS.cerebellum.below).toBe(true);
    expect(REGION_IDS.filter((r) => REGION_MARKS[r].deep).sort()).toEqual(['cerebellum', 'hippocampus', 'thalamus']);
  });
  it('numbers plates in roman', () => {
    expect([1, 4, 8].map(roman)).toEqual(['I', 'IV', 'VIII']);
  });
  it('leaves nothing of the retired stipple in the folder', () => {
    expect(() => statSync(new URL('public/deeplink/brain-stipple.bin', root))).toThrow();
  });
});
