/**
 * Every page unfurls as itself (docs/open-graph.md §0, design.md §7): its own title, its own description and its own
 * picture, shared with no other page.
 *
 * A link to a page is the page's first impression for anyone not on the site yet, and the failure is invisible from
 * inside it. This reads the sources and holds the parts that make it true by construction:
 *
 *   1. a public page's `head()` goes through `buildMeta` (or a helper built on it), never hand-rolled tags;
 *   2. no route file points at a card another page has: a section's card belongs to the section's front page, and a
 *      card named by a fixed id (`ogCardPath('game', 'altair')`) to one page. A page that names none gets one drawn
 *      from itself (`cardImageForPath`);
 *   3. no two fixed pages resolve to one card, and only the home page has the site's.
 *
 * What the reader is served, titles and descriptions included, is checked page by page against the built site by
 * `testing/integration/page-previews.test.ts`. There is no list of exceptions.
 */
import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { DYNAMIC_ROUTES, STATIC_ROUTES } from '@/lib/sitemap';
import { cardImageForPath, staticCardImageFor } from '@/lib/og/static-card-index';

const ROOT = process.cwd();
const ROUTES_DIR = resolve(ROOT, 'app/routes');

function pageRouteFiles(dir = ROUTES_DIR, acc: string[] = []): string[] {
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    if (statSync(full).isDirectory()) {
      if (entry !== 'api') pageRouteFiles(full, acc);
    } else if (entry.endsWith('.tsx')) acc.push(full);
  }
  return acc;
}

/** The URL path a route file serves (TanStack file naming; see sitemap-coverage.test.ts). */
function urlPathFor(file: string): string | null {
  const rel = relative(ROUTES_DIR, file)
    .replaceAll('\\', '/')
    .replace(/\.tsx$/, '');
  if (rel === '__root' || rel === '_site') return null;
  const segments = rel
    .split('[.]')
    .join('__ESCAPED_DOT__')
    .split('/')
    .flatMap((s) => s.split('.'))
    .map((s) => s.split('__ESCAPED_DOT__').join('.'))
    .filter((s) => s !== '' && !s.startsWith('_'))
    .map((s) => (s.endsWith('_') ? s.slice(0, -1) : s));
  const last = segments[segments.length - 1];
  if (last === 'index' || last === 'route') segments.pop();
  return `/${segments.join('/')}`;
}

const PUBLIC = new Set<string>([
  ...STATIC_ROUTES.map((r) => r.loc.split('?')[0] || '/'),
  ...Object.entries(DYNAMIC_ROUTES)
    .filter(([, section]) => section !== null)
    .map(([path]) => path),
]);

// `definePage<LoaderData>(` counts too: a page whose head reads typed loader
// data names the type argument, and it is the same helper.
// `storeTitleHead` calls buildMeta with the title's card on the server, and the route returns what it built.
const HEAD_HELPER = /\b(buildMeta|definePage|gameRouteHead|appRouteHead|appHubHead|titlePageHead|guidePageHead|vibeHead|storeTitleHead)(<[\w, ]+>)?\(|\bReturnType<typeof storeTitleHead>\s*\}\s*\}\)\s*=>\s*loaderData\?\.head/;

/**
 * A layout: `route.tsx`, or `x.tsx` next to an `x/` directory. Its page is the
 * index route inside, which is checked on its own.
 */
function isLayout(file: string): boolean {
  if (file.endsWith('/route.tsx')) return true;
  try {
    return statSync(file.replace(/\.tsx$/, '')).isDirectory();
  } catch {
    return false;
  }
}

/** Why a public route breaks the rule, or null when it keeps it. */
function violation(file: string): string | null {
  const src = readFileSync(file, 'utf8');
  if (!/component:/.test(src) || isLayout(file)) return null; // a redirect stub or a layout renders no page of its own
  if (!HEAD_HELPER.test(src)) return 'head() does not go through buildMeta';
  return /property: 'og:(title|description|image|url)'/.test(src) ? 'writes og: tags by hand' : null;
}

const results = pageRouteFiles()
  .map((file) => ({
    file: relative(ROOT, file),
    path: urlPathFor(file),
  }))
  .filter(
    (
      r,
    ): r is {
      file: string;
      path: string;
    } => r.path !== null && PUBLIC.has(r.path),
  )
  .map((r) => ({
    ...r,
    problem: violation(resolve(ROOT, r.file)),
  }));

/** `ogCardPath('kind', 'id')` or `ogCard: … { kind: 'kind', id: 'id' }`: a card named by a fixed id. */
const FIXED_CARD = /ogCardPath\('([\w-]+)', '([\w-]+)'\)|kind: '([\w-]+)', id: '([\w-]+)'/g;

describe('every public page has its own link preview', () => {
  it('finds the public routes it is meant to check', () => {
    expect(results.length).toBeGreaterThan(50);
  });

  it('builds its head with buildMeta', () => {
    const failing = results.filter((r) => r.problem).map((r) => `${r.file} (${r.path}): ${r.problem}`);
    expect(failing, 'use buildMeta, or a helper built on it (docs/open-graph.md §0)').toEqual([]);
  });

  it("never borrows another page's card", () => {
    const users = new Map<string, string[]>();
    for (const file of pageRouteFiles()) {
      for (const m of readFileSync(file, 'utf8').matchAll(FIXED_CARD)) {
        const card = `${m[1] ?? m[3]}/${m[2] ?? m[4]}`;
        users.set(card, [...(users.get(card) ?? []), relative(ROOT, file)]);
      }
    }
    const shared = [...users].filter(([card, files]) => card.startsWith('section/') || new Set(files).size > 1);
    expect(shared, 'leave `image` out: the page gets a card drawn from its own title, description and picture').toEqual(
      [],
    );
  });

  it('gives every fixed page a card no other page has', () => {
    const byCard = new Map<string, string[]>();
    for (const path of new Set(STATIC_ROUTES.map((r) => r.loc.split('?')[0] || '/'))) {
      const card = cardImageForPath(path);
      byCard.set(card, [...(byCard.get(card) ?? []), path]);
    }
    expect([...byCard.values()].filter((paths) => paths.length > 1)).toEqual([]);
    expect(byCard.get(staticCardImageFor('default'))).toEqual(['/']);
  });
});
