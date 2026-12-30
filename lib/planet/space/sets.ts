/**
 * Which look a page has at the space, known before the page is here. `web-rs/crates/ui/src/ground.rs` has the same list for
 * the pages Rust draws. One that React still draws takes the look of the set it is nearest to, until it has its own.
 */
import views from './views.json';

export type Set = keyof typeof views;

const NEAR: Partial<Record<Set, readonly string[]>> = {
  home: [''],
  games: [
    'compete',
    'hunt',
    'jams',
    'lights-out',
    'marathon',
    'progress',
    'progress_',
    'rmhbox-packs',
    'series',
    'tournaments',
    'wager',
  ],
  news: ['blog', 'photo-of-the-day'],
  explore: ['connections', 'feeds', 'search'],
  library: ['reading', 'saves', 'lists'],
  communities: ['c', 'rings', 'spaces'],
  store: ['advent', 'emoji-packs', 'exchange', 'rmexchange', 'wallet'],
  create: ['analytics', 'builds', 'canvas', 'create_', 'drafts', 'personas', 'user-builds'],
  inbox: ['calendar', 'groups', 'messages', 'when'],
  tools: ['mjify', 'translate'],
  services: ['help', 'office-hours'],
  security: ['safety'],
  quotes: ['psychology', 'qotd'],
  museum: ['roadmap', 'site-history'],
  out: ['share'],
  settings: ['account', 'admin', 'trash'],
  paper: ['cookies', 'copyright', 'privacy', 'terms'],
};
const NAMED = Object.fromEntries(
  Object.entries(NEAR).flatMap(([set, firsts]) => firsts.map((first) => [first, set])),
) as Record<string, Set>;

const partsOf = (path: string) => path.replace(/^\/[a-z]{2}(?=\/|$)/, '').split('/');
const firstOf = (path: string) => partsOf(path)[1] ?? '';

/** The set of the page at `path`. None for one whose colour is its own (a member's, a tag's) or that has no ground. */
export function setOf(path: string): Set | undefined {
  const first = firstOf(path);
  if (['u', 'tag', 'profile', 'post', 'inbox', 'home', 'paper'].includes(first)) return undefined;
  // The two study pages with a look of their own; a deck's pages have /study's.
  const second = partsOf(path)[2];
  if (first === 'study' && (second === 'browse' || second === 'stats')) return `study-${second}`;
  return NAMED[first] ?? (first in views ? (first as Set) : undefined);
}

export const viewOf = (set: Set): number[] => views[set];

/** Where the middle of a set's space stands on the page of 1600 by 1000, for the stylesheet. */
export const middleOf = (set: Set) => ({ '--x': String(views[set][8]), '--y': String(views[set][9]) });

/** The set of a page of the site that React draws, whatever its address: one with no set has Out's, the page that is not there. */
export function groundOf(path: string): Set {
  const first = firstOf(path);
  if (first === 'u') return /\/post\//.test(path) ? 'post' : 'profile';
  if (['moments', 'thread'].includes(first)) return 'post';
  return setOf(path) ?? (first in views ? (first as Set) : 'out');
}
