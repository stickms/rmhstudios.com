import { lazy, type ComponentType, type LazyExoticComponent } from 'react';

/**
 * A section that owns the shell's margin column (Steel L6) instead of the default search and lists. The margin is
 * still the shell's one grid track; only what is inside it changes, chosen by the route's path so the server HTML and
 * the first client render agree. The rail is its own lazy chunk, fetched only where the margin is displayed.
 *
 * Add a section here, not a branch in `MarginColumn`.
 */
export interface MarginTakeover {
  prefix: string;
  /** Take the margin on the prefix's pages but not on the prefix itself (a section whose index is the rail's list). */
  pagesOnly?: boolean;
  Rail: LazyExoticComponent<ComponentType>;
}

/**
 * Settings takes the margin for its list of pages (owner, 2026-12-08: no page "wider than normal"), so a settings page
 * keeps the one frame every page has (site-shell.css): the stem, the 640px reading column where the feed's is, and the
 * list where the margin's search and lists would be. Below 1280px, where the end track is empty, the page's own copy of
 * the list stands in that track (components/settings/settings.css). The hub (`/settings`) is that list, so it keeps the
 * default margin. `/med` took the margin until it became a full-screen app (roadmap item 11, owner 2026-11-23); its
 * live rail is mounted by `features/medschools/ui/shell/MedApp.tsx`.
 */
export const MARGIN_TAKEOVERS: readonly MarginTakeover[] = [
  {
    prefix: '/settings',
    pagesOnly: true,
    Rail: lazy(() => import('@/components/settings/SettingsMarginRail')),
  },
];

export function takeoverFor(pathname: string): MarginTakeover | null {
  const path = pathname.replace(/\/$/, '') || '/';
  return MARGIN_TAKEOVERS.find((t) => (path === t.prefix && !t.pagesOnly) || path.startsWith(`${t.prefix}/`)) ?? null;
}
