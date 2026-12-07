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
import { tourState, alidadeAngle } from '../brain/brain-math';
import { parseStipple } from '../brain/brain-gl';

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

describe('the engraved brain', () => {
  it('ships a stipple the renderer can parse, with every point in one of the eight regions', () => {
    const path = new URL('public/deeplink/brain-stipple.bin', root);
    const buf = readFileSync(path);
    const { count, data } = parseStipple(buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength));
    expect(statSync(path).size).toBe(4 + count * 10);
    expect(count).toBeGreaterThan(10_000);
    expect(data.length % count).toBe(0);
    const regions = new Uint8Array(buf.buffer, buf.byteOffset + 4 + count * 9, count);
    expect(Math.max(...regions)).toBeLessThan(REGION_IDS.length);
  });

  it('holds on the first and last plates at the ends of the scroll', () => {
    expect(tourState(0).active).toBe(0);
    expect(tourState(1).active).toBe(REGION_IDS.length - 1);
    expect(alidadeAngle(0, 8)).toBeCloseTo(22.5, 10);
  });
});
