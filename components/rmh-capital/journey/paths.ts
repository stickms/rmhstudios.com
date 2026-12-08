/**
 * The journey's chapters and their addresses: one mounted tape (Journey.tsx) shown at four addresses. Kept apart from
 * the chapters themselves so the top bar, the menu and links can ask about an address without loading them.
 */
import type { CapStaticTo } from '../ui/CapLink';

export type JourneyChapter = 'opening' | 'firm' | 'businesses' | 'deals';

/** The chapters in order, each with its address. */
export const JOURNEY: readonly { id: JourneyChapter; path: CapStaticTo }[] = [
  { id: 'opening', path: '/rmh-capital' },
  { id: 'firm', path: '/rmh-capital/firm' },
  { id: 'businesses', path: '/rmh-capital/businesses' },
  { id: 'deals', path: '/rmh-capital/deals' },
];

/** The route ids (app/routes/rmh-capital/) that show the journey, and the chapter each opens at. */
const ROUTE_CHAPTER: Record<string, JourneyChapter> = {
  '/rmh-capital/': 'opening',
  '/rmh-capital/firm': 'firm',
  '/rmh-capital/businesses/': 'businesses',
  '/rmh-capital/deals/': 'deals',
};

/** The chapter an address opens at, or undefined for every other address. A trailing slash is ignored. */
export function journeyChapterOf(pathname: string): JourneyChapter | undefined {
  const p = pathname.length > 1 ? pathname.replace(/\/+$/, '') : pathname;
  return JOURNEY.find((c) => c.path === p)?.id;
}

/** The chapter a matched route opens at, or undefined for every other route. */
export function journeyChapterOfRoute(routeId: string | undefined): JourneyChapter | undefined {
  return routeId ? ROUTE_CHAPTER[routeId] : undefined;
}

/** The address of a chapter. */
export function journeyPath(id: JourneyChapter): CapStaticTo {
  return JOURNEY.find((c) => c.id === id)!.path;
}
