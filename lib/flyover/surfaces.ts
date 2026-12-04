/**
 * Where the flyover runs (Sprint 16 Wave 0; owner O-16-1; plan §Surfaces). One row per route pattern, every row
 * `enabled: false` until the feature that adopts its family flips it (06, 20, 21, 24, 26), with a test that renders the
 * surface's markup and finds its `data-flyover-surface` marker. Before a row is enabled the flyover runs there only
 * with `?flyover=on` (03's QA override), which is how Wave 1 checks `/`.
 *
 * TABLE WITH OWNED BLOCKS (plan §Shared files): one block per surface family, headed by its owner's anchor and separated
 * by a blank line; a feature changes only its own block's rows.
 *
 * Patterns are TanStack-style paths: `$name` is one segment. In `FLYOVER_EXCLUDED` a trailing `/*` also covers every
 * path below. `lib/flyover/__tests__/surfaces.test.ts` holds that patterns parse, that no excluded pattern is a surface,
 * and that each enabled row's owner has a feature specification.
 */
import type { SurfaceKind } from './types';

export interface FlyoverSurfaceRow {
  readonly pattern: string;
  readonly kind: SurfaceKind;
  readonly enabled: boolean;
  /** The feature that adopts it, `s16-NN`. */
  readonly owner: `s16-${string}`;
}

export const FLYOVER_SURFACES: readonly FlyoverSurfaceRow[] = [
  // s16-06 home-feed
  { pattern: '/', kind: 'feed', enabled: true, owner: 's16-06' },

  // s16-20 posts-threads
  { pattern: '/u/$userid/post/$postid', kind: 'thread', enabled: true, owner: 's16-20' },
  { pattern: '/thread/$rootId', kind: 'thread', enabled: true, owner: 's16-20' },
  { pattern: '/feeds/$id', kind: 'feed', enabled: true, owner: 's16-20' },
  { pattern: '/series/$id', kind: 'thread', enabled: true, owner: 's16-20' },
  // Integration: main's #1963 made the question of the day a real post, so /qotd is 20's thread surface (PostDetail).
  { pattern: '/qotd', kind: 'thread', enabled: true, owner: 's16-20' },

  // s16-21 people-discovery
  { pattern: '/u/$userid', kind: 'profile', enabled: true, owner: 's16-21' },
  { pattern: '/explore', kind: 'discovery', enabled: true, owner: 's16-21' },
  { pattern: '/tag/$tag', kind: 'discovery', enabled: true, owner: 's16-21' },
  { pattern: '/c/$slug', kind: 'discovery', enabled: true, owner: 's16-21' },
  { pattern: '/c/$slug/read/$id', kind: 'discovery', enabled: true, owner: 's16-21' },
  { pattern: '/follows', kind: 'profile', enabled: true, owner: 's16-21' },

  // s16-24 inbox-collections
  { pattern: '/messages', kind: 'inbox', enabled: true, owner: 's16-24' },
  { pattern: '/saves', kind: 'collection', enabled: true, owner: 's16-24' },
  { pattern: '/lists/$id', kind: 'collection', enabled: true, owner: 's16-24' },
  { pattern: '/history', kind: 'collection', enabled: true, owner: 's16-24' },
  { pattern: '/drafts', kind: 'collection', enabled: true, owner: 's16-24' },

  // s16-26 reading-surfaces
  { pattern: '/blog/$slug', kind: 'reading', enabled: true, owner: 's16-26' },
  { pattern: '/news', kind: 'reading', enabled: true, owner: 's16-26' },
  { pattern: '/news/$slug', kind: 'reading', enabled: true, owner: 's16-26' },
  { pattern: '/library', kind: 'reading', enabled: true, owner: 's16-26' },
  { pattern: '/reading', kind: 'reading', enabled: true, owner: 's16-26' },
  { pattern: '/site-history', kind: 'reading', enabled: true, owner: 's16-26' },
];

export interface FlyoverExclusion {
  readonly what: string;
  /** Paths it covers; empty when the exclusion is not a route (a class, an overlay, an island document). */
  readonly patterns: readonly string[];
  readonly reason: string;
}

/** Never a surface, with the reason (plan §Surfaces, excluded table). */
export const FLYOVER_EXCLUDED: readonly FlyoverExclusion[] = [
  {
    what: 'Full-screen games and apps (html.app-route, L8)',
    patterns: [],
    reason: 'They are not the site tier and keep their own look and their own canvases.',
  },
  {
    what: 'A conversation, a group chat',
    patterns: ['/messages/$conversationId', '/messages/requests', '/groups/*'],
    reason: 'Bottom-anchored, a composer always focused; tilting a chat you type into helps nobody.',
  },
  {
    what: 'Settings, account, security, wallet, store, checkout, membership',
    patterns: ['/settings/*', '/account/*', '/security', '/wallet', '/store/*'],
    reason: 'Forms and money: a control must sit exactly where the reader expects it.',
  },
  {
    what: 'Admin, moderation queue, analytics, developer console',
    patterns: ['/admin/*', '/analytics', '/developer/*'],
    reason: 'Tools and data tables (D10 is open).',
  },
  {
    what: 'Composer and editors (compose sheet, article editor, MDX editor)',
    patterns: ['/create/*'],
    reason: 'Editing surfaces.',
  },
  {
    what: 'Login, legal (terms, privacy, cookies, copyright), help',
    patterns: ['/login', '/terms', '/privacy', '/cookies', '/copyright', '/help'],
    reason: 'Top-level or reference pages where the original must be literal.',
  },
  {
    what: 'Catalogues of tiles (games and apps grid, store, library collections grid)',
    patterns: ['/games', '/arcade'],
    reason: 'A 2D tile grid needs a slab layout of its own and a buy path; recorded as a follow-up.',
  },
  {
    what: 'Dialogs, sheets, menus, popovers anywhere',
    patterns: [],
    reason: 'Overlays are chrome (P-7).',
  },
  {
    what: 'Island documents (features/*/island.tsx: Cursed Logic, Nightrail, Signal Forge, Vega, Void Breaker)',
    patterns: [],
    reason: 'Islands never reach the site shell (islands.test.ts); they are games anyway.',
  },
];

/** The segments of a pattern, or null when it does not parse (absolute, no empty or malformed segment). */
export function parsePattern(pattern: string): string[] | null {
  if (pattern === '/') return [];
  if (!pattern.startsWith('/') || pattern.endsWith('/')) return null;
  const segments = pattern.slice(1).split('/');
  for (const [i, s] of segments.entries()) {
    if (s === '*') {
      if (i !== segments.length - 1 || i === 0) return null;
    } else if (!/^\$?[A-Za-z0-9][A-Za-z0-9._-]*$/.test(s)) return null;
  }
  return segments;
}

/** Whether `pathname` matches `pattern` (`$name` is one segment; a trailing `*` is the pattern's own path and below). */
export function matchPattern(pattern: string, pathname: string): boolean {
  const want = parsePattern(pattern);
  if (!want) return false;
  const path = pathname.replace(/\/+$/, '');
  const got = path === '' ? [] : path.slice(1).split('/');
  const subtree = want[want.length - 1] === '*';
  const fixed = subtree ? want.slice(0, -1) : want;
  if (subtree ? got.length < fixed.length : got.length !== fixed.length) return false;
  return fixed.every((s, i) => s.startsWith('$') || s === got[i]);
}

/** The surface row for a pathname, enabled or not; null on every other page. */
export function surfaceFor(pathname: string): FlyoverSurfaceRow | null {
  return FLYOVER_SURFACES.find((row) => matchPattern(row.pattern, pathname)) ?? null;
}
