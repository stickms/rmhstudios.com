/**
 * The reading surfaces in the flyover (Sprint 16, 26): the six routes are enabled rows of kind `reading` owned by 26, none
 * of them is an island document (islands never reach the site shell, so the flyover cannot run there), and the markup each
 * one adds is exactly the surface marker and the post-hydration end marker: nothing in the server HTML that the client
 * render could disagree with. The components are read as source: `lib/` tests do not import `components/`, and their hooks need the router and the query client (no jsdom).
 */
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { FeatureManifestSchema } from '@/lib/core/feature';
import { FLYOVER_SURFACES, matchPattern, surfaceFor } from '../surfaces';

const ROOT = join(__dirname, '../../..');
const ROUTES = ['/blog/$slug', '/news', '/news/$slug', '/library', '/reading', '/site-history'] as const;
const sample = (pattern: string) => pattern.replace(/\$[A-Za-z]+/g, 'x1');
const read = (file: string) => readFileSync(join(ROOT, file), 'utf8');

describe('the six reading routes', () => {
  it('are enabled rows of kind reading, owned by 26', () => {
    for (const pattern of ROUTES) {
      const row = FLYOVER_SURFACES.find((r) => r.pattern === pattern);
      expect(row, pattern).toBeDefined();
      expect(row?.kind).toBe('reading');
      expect(row?.owner).toBe('s16-26');
      expect(row?.enabled, pattern).toBe(true);
      expect(surfaceFor(sample(pattern))?.pattern).toBe(pattern);
    }
    expect(FLYOVER_SURFACES.filter((r) => r.owner === 's16-26').map((r) => r.pattern)).toEqual([...ROUTES]);
  });

  it('are not islands: no island feature owns any of their paths (FeatureManifestSchema scan)', async () => {
    const islands = readdirSync(join(ROOT, 'features')).filter((id) =>
      existsSync(join(ROOT, 'features', id, 'island.tsx')),
    );
    expect(islands.length).toBeGreaterThan(0);
    for (const id of islands) {
      const mod = (await import(`@features/${id}/feature`)) as { default: unknown };
      const manifest = FeatureManifestSchema.parse(mod.default);
      for (const pattern of ROUTES) {
        expect(matchPattern(manifest.basePath, sample(pattern)), `${id} (${manifest.basePath}) vs ${pattern}`).toBe(
          false,
        );
        expect(matchPattern(`${manifest.basePath}/*`, sample(pattern)), `${id} subtree vs ${pattern}`).toBe(false);
      }
    }
  });

  it('are served by route modules that render a component and never an island document', () => {
    for (const file of [
      'app/routes/_site/news/index.tsx',
      'app/routes/_site/news/$slug.tsx',
      'app/routes/_site/library/index.tsx',
      'app/routes/_site/site-history.tsx',
    ]) {
      expect(read(file), file).not.toContain('renderIslandDocument');
    }
  });
});

describe('the markers', () => {
  it('SiteHistoryTimeline marks its spine as a reading surface, with the end marker from the hydration-safe hook', () => {
    const src = read('components/site-history/SiteHistoryTimeline.tsx');
    expect(src).toContain('<Spine flyover="reading" data-fly-end={flyEnd}>');
    expect(src).toContain('useFlyoverEnd(true)');
  });

  it.each([
    ['components/reading/ArticleBody.tsx', 1],
    ['components/news/NewsFront.tsx', 2],
    ['components/reading/MyReadingView.tsx', 1],
    ['app/routes/_site/library/index.tsx', 1],
    ['app/routes/_site/news/$slug.tsx', 1],
  ])('%s carries the marker on an element it renders, with a hydration-safe end marker', (file, count) => {
    const src = read(file);
    expect(src.match(/data-flyover-surface="reading"/g)).toHaveLength(count);
    expect(src.match(/data-fly-end=\{flyEnd\}/g)).toHaveLength(count);
    expect(src).toContain('useFlyoverEnd(true)');
    // No wrapper element: the attribute is on an element that was already there.
    expect(src).not.toContain('<FlyoverSurface');
  });
});
