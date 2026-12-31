/**
 * Which look a page has at the space, known before the page is here. `web-rs/crates/ui/src/ground.rs` has the same list for
 * the pages Rust draws. Every page React draws loads this file first, so it has the names alone: the numbers are
 * `drawing.ts`'s. One that React still draws takes the look of the set it is nearest to (`NEAR`), until it has its own.
 */
import type views from './views.json';
import names from './names.json';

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
  blog: ['blog'],
  news: ['photo-of-the-day'],
  explore: ['connections', 'feeds', 'search'],
  library: ['reading', 'saves', 'lists'],
  communities: ['c', 'rings', 'spaces'],
  store: ['advent', 'emoji-packs', 'exchange', 'rmexchange', 'wallet'],
  create: ['analytics', 'builds', 'canvas', 'create_', 'drafts', 'personas', 'share', 'user-builds'],
  inbox: ['calendar', 'groups', 'messages', 'when'],
  tools: ['mjify'],
  stones: ['translate'],
  services: ['office-hours'],
  help: ['help'],
  rope: ['safety'],
  quotes: ['psychology', 'qotd'],
  strata: ['site-history'],
  settings: ['trash'],
  door: ['account', 'login', 'oauth', 'reset-password'],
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
  if (first === 'games' && second === 'store') return 'shop-front';
  if (first === 'study' && (second === 'browse' || second === 'stats' || second === 'review')) return `study-${second}`;
  if (first === 'study' && partsOf(path)[3] === 'practice') return 'study-practice';
  return names.includes(first) ? (first as Set) : NAMED[first];
}

/** The set of a page of the site that React draws, whatever its address: one with no set has Out's, the page that is not there. */
export function groundOf(path: string): Set {
  const first = firstOf(path);
  if (first === 'u') return /\/post\//.test(path) ? 'post' : 'profile';
  if (['moments', 'thread'].includes(first)) return 'post';
  return setOf(path) ?? (names.includes(first) ? (first as Set) : 'out');
}
