/**
 * Rebar & Rutabaga: the site's pages, each with the ground it is set on. The menu overlay draws a swatch from this (a
 * guest sees at once that every page is a different room) and the pearl wipe fills with the ground of the page it is
 * going to, so the circle that covers the old page is already the colour of the new one.
 *
 * Pages not yet redesigned keep the velvet of the old house until their own chunk lands.
 */
import { COURSE_THEME } from './theme';
import { isCourseId } from './course-ids';

export type PageKey = 'index' | 'menu' | 'kitchen' | 'cellar' | 'house' | 'rooms' | 'private-dining' | 'reservations' | 'visit';

export interface PageGround {
  key: PageKey;
  path: string;
  bg: string;
  dot: string;
}

const VELVET = { bg: '#0a0807', dot: '#c9a24f' };

export const PAGE_GROUNDS: readonly PageGround[] = [
  { key: 'index', path: '/rebar-rutabaga', bg: '#0b0907', dot: '#ffb45a' },
  { key: 'menu', path: '/rebar-rutabaga/menu', bg: '#f3f3ef', dot: '#cf3a1d' },
  { key: 'kitchen', path: '/rebar-rutabaga/kitchen', bg: '#262b30', dot: '#4fd1e8' },
  { key: 'cellar', path: '/rebar-rutabaga/cellar', bg: '#0d2a22', dot: '#e9c0a0' },
  { key: 'house', path: '/rebar-rutabaga/house', bg: '#b9b5ab', dot: '#a63f17' },
  { key: 'rooms', path: '/rebar-rutabaga/rooms', bg: '#0c3558', dot: '#f5e27a' },
  { key: 'private-dining', path: '/rebar-rutabaga/private-dining', bg: '#f0e8d6', dot: '#7a1f2b' },
  { key: 'reservations', path: '/rebar-rutabaga/reservations', bg: '#dde5d6', dot: '#a3201a' },
  { key: 'visit', path: '/rebar-rutabaga/visit', ...VELVET },
];

/** The chrome ground, used by the 404 and anything unlisted. */
export const CHROME_BG = '#16191b';

/** The ground of the page at `pathname`, for the pearl wipe. */
export function groundFor(pathname: string): string {
  const clean = pathname.replace(/\/+$/, '') || '/';
  const course = /^\/rebar-rutabaga\/menu\/([^/]+)$/.exec(clean);
  if (course && isCourseId(course[1]!)) return COURSE_THEME[course[1]].bg;
  return PAGE_GROUNDS.find((p) => p.path === clean)?.bg ?? CHROME_BG;
}
