import { createElement, lazy, type ComponentType, type LazyExoticComponent } from 'react';

/**
 * A section that owns the shell's margin column (Steel L6) instead of the default search and lists. The margin is
 * still the shell's one grid track; only what is inside it changes, chosen by the route's path so the server HTML and
 * the first client render agree. The rail is its own lazy chunk, drawn on the server at every width so the page never
 * moves when it arrives (the section's page has already loaded its code; the margin is not displayed below 1280px).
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

/**
 * The rails the section's own page module has already loaded, by prefix. The section registers its rail when its page
 * module is evaluated, which the router does before the server renders and before the client hydrates, so the margin
 * draws it at once in both and never suspends: a lazy rail that suspended on the client fell back to nothing for a
 * moment after hydration, and the margin's dock jumped up and back. The lazy `Rail` is the fallback for a navigation
 * that renders the margin before the page's module has loaded.
 */
const loadedRails = new Map<string, ComponentType>();

export function registerTakeoverRail(prefix: string, Rail: ComponentType) {
  loadedRails.set(prefix, Rail);
}

/** The takeover's rail: the loaded one if its section has registered it, else the lazy chunk. */
export function TakeoverRail({ takeover }: { takeover: MarginTakeover }) {
  return createElement(loadedRails.get(takeover.prefix) ?? takeover.Rail);
}

export function takeoverFor(pathname: string): MarginTakeover | null {
  const path = pathname.replace(/\/$/, '') || '/';
  return MARGIN_TAKEOVERS.find((t) => (path === t.prefix && !t.pagesOnly) || path.startsWith(`${t.prefix}/`)) ?? null;
}
