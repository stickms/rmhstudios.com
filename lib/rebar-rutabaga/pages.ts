/**
 * Rebar & Rutabaga: the site's pages. The menu overlay draws each page's figure glyph from this (a disc for the
 * menu, a docket for the kitchen, a bottle for the cellar...) beside a cut-out picture, and the page-to-page wipe floods
 * the screen in the destination page's colours (the maximalist redesign, 2026-12-17: every page has its own clashing
 * palette, so the wipe is no longer one steel circle).
 */
import { COURSES } from './menu';

export type PageKey =
  'index' | 'menu' | 'kitchen' | 'cellar' | 'house' | 'rooms' | 'private-dining' | 'reservations' | 'visit';

/** The figure each page is drawn from, as a glyph in the menu overlay. */
export type PageGlyph = 'candle' | 'disc' | 'docket' | 'bottle' | 'hook' | 'plan' | 'setting' | 'tally' | 'arrow';

/** Three colours a wipe floods with, bottom layer first. */
export type WipeInks = readonly [string, string, string];

export interface PageEntry {
  key: PageKey;
  path: string;
  glyph: PageGlyph;
  /** The torn-paper splash that covers the screen on the way to this page. */
  wipe: WipeInks;
  /** The chrome's cut-out picture for this page in the menu overlay (`public/rebar-rutabaga/collage/chrome/<pic>-*.webp`). */
  pic: string;
}

export const PAGE_GROUNDS: readonly PageEntry[] = [
  { key: 'index', path: '/rebar-rutabaga', glyph: 'candle', wipe: ['#ff3b1f', '#14e0c8', '#ffe14d'], pic: 'lamp' },
  {
    key: 'menu',
    path: '/rebar-rutabaga/menu',
    glyph: 'disc',
    wipe: ['#ff2fa0', '#1d2bff', '#c8ff2e'],
    pic: 'radiolaria',
  },
  {
    key: 'kitchen',
    path: '/rebar-rutabaga/kitchen',
    glyph: 'docket',
    wipe: ['#ff8a00', '#00a86b', '#ff3df2'],
    pic: 'kochi-fish',
  },
  {
    key: 'cellar',
    path: '/rebar-rutabaga/cellar',
    glyph: 'bottle',
    wipe: ['#6b00ff', '#ff5a36', '#a6ff00'],
    pic: 'alabastron',
  },
  {
    key: 'house',
    path: '/rebar-rutabaga/house',
    glyph: 'hook',
    wipe: ['#00b3ff', '#ff0054', '#ffd400'],
    pic: 'foundry',
  },
  { key: 'rooms', path: '/rebar-rutabaga/rooms', glyph: 'plan', wipe: ['#00ff9c', '#ff4f00', '#3a00c9'], pic: 'heart' },
  {
    key: 'private-dining',
    path: '/rebar-rutabaga/private-dining',
    glyph: 'setting',
    wipe: ['#d4007a', '#ffe600', '#0047ff'],
    pic: 'decanter',
  },
  {
    key: 'reservations',
    path: '/rebar-rutabaga/reservations',
    glyph: 'tally',
    wipe: ['#ff1744', '#2bff88', '#2200aa'],
    pic: 'turtle-bell',
  },
  {
    key: 'visit',
    path: '/rebar-rutabaga/visit',
    glyph: 'arrow',
    wipe: ['#0099ff', '#ff7700', '#e6ff00'],
    pic: 'map-1866',
  },
];

/** A course page (`/rebar-rutabaga/menu/<id>`) floods in its own colours, apart from the menu's. */
export const COURSE_WIPE: WipeInks = ['#ff00c8', '#00ffd5', '#ff9900'];
/** An address the site does not have floods in the pinball machine's colours. */
export const STATUS_WIPE: WipeInks = ['#2d1bff', '#ff2bd6', '#fff200'];

const trim = (p: string) => p.replace(/\/+$/, '') || '/';

/** The colours of the wipe on the way to `pathname`. */
export function wipeInksFor(pathname: string): WipeInks {
  const p = trim(pathname);
  if (/^\/rebar-rutabaga\/menu\/[^/]+$/.test(p)) return COURSE_WIPE;
  return PAGE_GROUNDS.find((g) => g.path === p)?.wipe ?? STATUS_WIPE;
}

/**
 * The folder under `public/rebar-rutabaga/collage/` that holds the pictures (and their `CREDITS.md`) of the page at
 * `pathname`: the page's surface key. An address the site does not have shows the status page's pictures.
 */
export function collageKeyFor(pathname: string): string {
  const p = trim(pathname);
  if (p === '/rebar-rutabaga') return 'index';
  // Each course page keeps its pictures in its own folder, collage/course/<slug>.
  const course = /^\/rebar-rutabaga\/menu\/([a-z0-9-]+)$/.exec(p);
  if (course) return COURSES.some((c) => c.id === course[1]) ? `course/${course[1]}` : 'status';
  const key = PAGE_GROUNDS.find((g) => g.path === p)?.key;
  if (key === 'private-dining') return 'private';
  return key ?? 'status';
}
