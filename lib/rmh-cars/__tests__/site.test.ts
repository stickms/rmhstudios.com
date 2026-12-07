// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { RIDE_CLASSES } from '@/lib/rideshare/classes';
import { getCarBody } from '@/lib/rideshare/cars';
import { LEGACY_REDIRECTS, legacyRedirectFor } from '@/lib/route/legacy-redirects';
import {
  MODEL_CLASS,
  MODEL_HEAD,
  MODEL_SLUGS,
  PAGE_HEAD,
  PAGE_SLUGS,
  isModelSlug,
  isPageSlug,
  modelSlugFor,
} from '../site';
import { bodyDimensions, formatMetres } from '../specs';
import { carsSitemapRoutes } from '../sitemap';

describe('the Mews data tables', () => {
  it('names one model per rideshare class, each class exactly once', () => {
    const classes = MODEL_SLUGS.map((s) => MODEL_CLASS[s]);
    expect(new Set(classes).size).toBe(MODEL_SLUGS.length);
    expect([...classes].sort()).toEqual(RIDE_CLASSES.map((c) => c.id).sort());
    for (const slug of MODEL_SLUGS) expect(modelSlugFor(MODEL_CLASS[slug])).toBe(slug);
  });

  it('gives every model and every page its own title and description', () => {
    const titles = new Set<string>();
    for (const slug of MODEL_SLUGS) {
      const [title, description] = MODEL_HEAD[slug];
      expect(title.length).toBeGreaterThan(3);
      expect(description.length).toBeGreaterThan(30);
      titles.add(title);
    }
    for (const slug of PAGE_SLUGS) {
      const [title, description] = PAGE_HEAD[slug];
      expect(description.length).toBeGreaterThan(30);
      titles.add(title);
    }
    expect(titles.size).toBe(MODEL_SLUGS.length + PAGE_SLUGS.length);
  });

  it('keeps model and page slugs apart, so /rmh-cars/$page never shadows a real route', () => {
    for (const slug of PAGE_SLUGS) expect(isModelSlug(slug)).toBe(false);
    for (const slug of MODEL_SLUGS) expect(isPageSlug(slug)).toBe(false);
    for (const reserved of ['models', 'ride', 'drive', '']) expect(isPageSlug(reserved)).toBe(false);
  });
});

describe('param validation', () => {
  it('accepts exactly the declared slugs', () => {
    for (const slug of MODEL_SLUGS) expect(isModelSlug(slug)).toBe(true);
    for (const slug of PAGE_SLUGS) expect(isPageSlug(slug)).toBe(true);
  });

  it('refuses anything else, including near misses and prototype keys', () => {
    for (const bad of ['X', 'rmh-x', 'RMH_X', 'heli ', '../x', 'constructor', '__proto__', 'toString']) {
      expect(isModelSlug(bad), bad).toBe(false);
      expect(isPageSlug(bad), bad).toBe(false);
    }
  });
});

describe('body dimensions', () => {
  it('derives positive, ordered figures for every body', () => {
    for (const slug of MODEL_SLUGS) {
      const d = bodyDimensions(getCarBody(MODEL_CLASS[slug])!);
      expect(d.length, slug).toBeGreaterThan(0);
      expect(d.height, slug).toBeGreaterThan(0);
      expect(d.width, slug).toBeGreaterThan(0);
      expect(d.wheelbase, slug).toBeGreaterThan(0);
      expect(d.wheelbase, slug).toBeLessThan(d.length);
    }
  });

  it('gives only the helicopter a rotor', () => {
    for (const slug of MODEL_SLUGS) {
      const d = bodyDimensions(getCarBody(MODEL_CLASS[slug])!);
      if (slug === 'heli') expect(d.rotor).toBeGreaterThan(d.length / 2);
      else expect(d.rotor ?? 0).toBe(0);
    }
  });

  it('formats metres to two places with a thin space', () => {
    expect(formatMetres(4.5)).toBe('4.50 m');
  });
});

describe('the old addresses', () => {
  it('301 to the Mews', () => {
    expect(legacyRedirectFor('/services/cars')).toBe('/rmh-cars/models');
    expect(legacyRedirectFor('/rideshare')).toBe('/rmh-cars/rideshare');
    expect(legacyRedirectFor('/rideshare/')).toBe('/rmh-cars/rideshare');
    expect(legacyRedirectFor('/rideshare/ride')).toBe('/rmh-cars/ride');
    expect(legacyRedirectFor('/rideshare/drive')).toBe('/rmh-cars/drive');
    expect(LEGACY_REDIRECTS['/rmh-cars']).toBeUndefined();
  });
});

describe('the sitemap entries', () => {
  it('list every model and editorial page once, and never the apps', () => {
    const locs = carsSitemapRoutes().map((r) => r.loc);
    expect(new Set(locs).size).toBe(locs.length);
    expect(locs).toHaveLength(MODEL_SLUGS.length + PAGE_SLUGS.length);
    for (const slug of MODEL_SLUGS) expect(locs).toContain(`/rmh-cars/models/${slug}`);
    for (const slug of PAGE_SLUGS) expect(locs).toContain(`/rmh-cars/${slug}`);
    expect(locs).not.toContain('/rmh-cars/ride');
    expect(locs).not.toContain('/rmh-cars/drive');
  });
});
