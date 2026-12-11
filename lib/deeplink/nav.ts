/**
 * RMH Deeplink's navigation as data: the sections the header, the menu and the footer list, the reading order the
 * previous and next links follow, and the path of a page (its crumbs). Every page in `site.ts` appears exactly once in
 * the sections and exactly once in the reading order (`components/deeplink/__tests__/nav.test.ts`). Labels are words, so
 * they live in `components/deeplink/nav-labels.ts`; this file holds addresses only and stays free of React.
 */
import { CAPABILITY_IDS, REGION_IDS } from './site';
import type { CapabilityId, DeeplinkPage, RegionId } from './site';

export type NavPath =
  | '/deeplink'
  | `/deeplink/${DeeplinkPage}`
  | `/deeplink/capabilities/${CapabilityId}`
  | `/deeplink/atlas/${RegionId}`;

export type NavSectionId = 'co-scientist' | 'capabilities' | 'instrument' | 'atlas' | 'research' | 'about';

export interface NavSection {
  id: NavSectionId;
  /** The section's own page, where it has one. Research and About are groups and have none. */
  to?: NavPath;
  /** The pages under it, in order. */
  items: readonly NavPath[];
}

/** The sections in the order the header lists them. The clinic's rooms come before them (`CLINIC_ROOMS`). */
export const NAV_SECTIONS: readonly NavSection[] = [
  { id: 'co-scientist', to: '/deeplink/co-scientist', items: [] },
  { id: 'instrument', to: '/deeplink/instrument', items: [] },
  { id: 'capabilities', to: '/deeplink/capabilities', items: CAPABILITY_IDS.map((c) => `/deeplink/capabilities/${c}` as const) },
  { id: 'atlas', to: '/deeplink/atlas', items: REGION_IDS.map((r) => `/deeplink/atlas/${r}` as const) },
  { id: 'research', items: ['/deeplink/methods', '/deeplink/open-problems', '/deeplink/bibliography'] },
  { id: 'about', items: ['/deeplink/overview', '/deeplink/charter', '/deeplink/ethics', '/deeplink/glossary'] },
];

/**
 * The order a reader meets the pages in: who we are, how the co-scientist works, what it does, the instrument and the
 * atlas, then how it is judged, and the record. Previous and next links walk this list.
 */
export const READING_ORDER: readonly NavPath[] = [
  '/deeplink/overview',
  '/deeplink/charter',
  '/deeplink/co-scientist',
  '/deeplink/capabilities',
  ...CAPABILITY_IDS.map((c) => `/deeplink/capabilities/${c}` as const),
  '/deeplink/instrument',
  '/deeplink/atlas',
  ...REGION_IDS.map((r) => `/deeplink/atlas/${r}` as const),
  '/deeplink/methods',
  '/deeplink/open-problems',
  '/deeplink/bibliography',
  '/deeplink/ethics',
  '/deeplink/glossary',
];

/** Every page the sections list, in menu order. */
export const NAV_PAGES: readonly NavPath[] = NAV_SECTIONS.flatMap((s) => (s.to ? [s.to, ...s.items] : [...s.items]));

export const normalizePath = (pathname: string) => pathname.replace(/\/+$/, '') || '/';

export function sectionOfPath(pathname: string): NavSection | undefined {
  const p = normalizePath(pathname);
  return NAV_SECTIONS.find((s) => s.to === p || (s.items as readonly string[]).includes(p));
}

/** The page before and after this one in the reading order. The first has no previous and the last no next. */
export function adjacentPages(pathname: string): { prev?: NavPath; next?: NavPath } {
  const i = (READING_ORDER as readonly string[]).indexOf(normalizePath(pathname));
  if (i < 0) return {};
  return { prev: READING_ORDER[i - 1], next: READING_ORDER[i + 1] };
}

/** The pages of this page's section, its own page first, or nothing where the section has one page. */
export function sectionPages(pathname: string): { section: NavSection; pages: readonly NavPath[] } | undefined {
  const section = sectionOfPath(pathname);
  if (!section) return undefined;
  const pages = section.to ? [section.to, ...section.items] : section.items;
  return pages.length > 1 ? { section, pages } : undefined;
}

/**
 * The path from the front page to this one: the section (a link where it has a page of its own) and the page. Empty for
 * the front page and for an address that is not a page.
 */
export function crumbsOf(pathname: string): { section: NavSection; page?: NavPath } | undefined {
  const p = normalizePath(pathname);
  const section = sectionOfPath(p);
  if (!section) return undefined;
  return section.to === p ? { section } : { section, page: p as NavPath };
}
