/**
 * The Homes layout faults the owner reported, pinned at the source so they cannot come back unnoticed.
 * (What the page looks like is checked in a browser; these hold the causes.)
 */
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { PAGE_ACCENT, PAGE_BG, pageKeyFor, type HomesPageKey } from '@/lib/homes/pages';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const grid = read('../ListingGrid.tsx');
const card = read('../ListingCard.tsx');
const map = read('../index/map-style.ts');
const mapView = read('../index/PlatMap.tsx');

describe('Homes: the list', () => {
  it('sizes grid columns from the space the grid has, never from the viewport', () => {
    expect(grid).toContain('grid-cols-[repeat(auto-fill,minmax(min(100%,240px),1fr))]');
    // The header comment quotes the old classes; the code below it must not use them.
    expect(grid.slice(grid.indexOf('import '))).not.toMatch(/\b(sm|md|lg|xl):grid-cols-/);
  });

  it('keeps the price and each fact on one line and gives the title two', () => {
    expect(card.match(/whitespace-nowrap/g)?.length).toBeGreaterThanOrEqual(3);
    expect(card).toContain('line-clamp-2');
    expect(card).not.toContain('line-clamp-1');
  });

  it('keeps the save control out of the link and at a 44px target', () => {
    const link = card.slice(card.indexOf('<Link'), card.indexOf('</Link>'));
    expect(link).not.toContain('FavoriteButton');
    expect(read('../FavoriteButton.tsx')).toContain('size-11');
  });
});

describe('Homes: the map', () => {
  it('fetches its tiles from a host both content security policies let it connect to', () => {
    // MapLibre loads raster tiles with fetch(), which `connect-src` governs, not `img-src`. The host was
    // missing from both policies, so in production the map drew its pins on an empty canvas.
    const host = /tiles: \['(https:\/\/[^/']+)\//.exec(map)?.[1];
    expect(host).toBe('https://tile.openstreetmap.org');
    const connect = (policy: string) => /connect-src ([^;]+)/.exec(policy)?.[1] ?? '';
    // Read as text: a component test may not import a `.server` module (boundaries/server-value-import).
    // Only the site policy (buildCspPolicy): the vibe frame policy has its own, narrower connect-src.
    const policySource = read('../../../lib/csp/policy.server.ts');
    const sitePolicy = policySource.slice(
      policySource.indexOf('export function buildCspPolicy'),
      policySource.indexOf('export function buildFramePolicy'),
    );
    expect(sitePolicy.length).toBeGreaterThan(0);
    const mirror = sitePolicy.split('\n').filter((line) => line.includes('"connect-src '));
    expect(mirror).toHaveLength(1);
    expect(mirror[0]).toContain(host);
    const apache = read('../../../deploy/apache/rmhstudios.conf');
    const enforced = apache
      .split('\n')
      .filter((line) => /^\s*Header\b.*Content-Security-Policy/.test(line) && line.includes('connect-src'));
    expect(enforced.length).toBeGreaterThan(0);
    for (const line of enforced) expect(connect(line)).toContain(host);
  });

  it('refits once the map exists', () => {
    expect(mapView).toContain('setReady(true)');
  });
});

describe('Homes: the six pages', () => {
  const pages: HomesPageKey[] = ['index', 'listing', 'compare', 'submit', 'manage', 'split', 'status'];

  it('maps every route id to its page, and anything else to the status page', () => {
    expect(pageKeyFor('/homes/')).toBe('index');
    expect(pageKeyFor('/homes/listing/$id')).toBe('listing');
    expect(pageKeyFor('/homes/compare')).toBe('compare');
    expect(pageKeyFor('/homes/rent-split')).toBe('split');
    expect(pageKeyFor('/homes/nowhere')).toBe('status');
    expect(pageKeyFor(undefined)).toBe('status');
  });

  it('gives every page a ground and an accent', () => {
    for (const p of pages) {
      expect(PAGE_BG[p]).toMatch(/^#[0-9a-f]{6}$/);
      expect(PAGE_ACCENT[p]).toMatch(/^#[0-9a-f]{6}$/);
    }
  });

  it('keeps the table of grounds equal to what each page sheet paints', () => {
    const sheets: Array<[HomesPageKey, string]> = [
      ['index', '../pages/index.css'],
      ['listing', '../pages/listing.css'],
      ['compare', '../pages/compare.css'],
      ['split', '../pages/rent-split.css'],
    ];
    for (const [key, file] of sheets) {
      expect(read(file)).toContain(`--p-bg: ${PAGE_BG[key]};`);
    }
  });

  it('loads each page its own faces and sheet, so no other page downloads them', () => {
    const routes: Array<[string, string]> = [
      ['index.tsx', 'homes-index.css'],
      ['listing.$id.tsx', 'homes-listing.css'],
      ['compare.tsx', 'homes-compare.css'],
      ['rent-split.tsx', 'homes-rent-split.css'],
    ];
    for (const [file, fonts] of routes) {
      const src = read(`../../../app/routes/homes/${file}`);
      expect(src).toContain(fonts);
      expect(src).toContain('preloadFont(');
    }
  });
});
